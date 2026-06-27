(function () {
  "use strict";

  const INITIAL_RECONNECT_MS = 1000;
  const MAX_RECONNECT_MS = 30000;
  const CONTROL_PENDING_TIMEOUT_MS = 5000;
  const SCROLL_PIN_THRESHOLD = 32;
  const PIPELINE_EVENT_TYPE = {
    partialText: "partial_text",
    finalText: "final_text",
    commandBlocked: "command_blocked",
  };

  const COLORS = {
    amber: "#d4a017",
    amberDim: "#8a6a10",
    border: "#444444",
    console: "#0d0d10",
    green: "#33cc66",
    greenDim: "#1c6e3a",
    surface: "#2e2e34",
    textDim: "#888888",
  };

  const params = new URLSearchParams(window.location.search);
  const samplePreview = params.get("preview") === "sample";

  const dock = document.getElementById("dock");
  const btnComms = document.getElementById("btn-comms");
  const btnVoice = document.getElementById("btn-voice");
  const voiceLabel = document.getElementById("voice-label");
  const voiceLamp = document.getElementById("voice-lamp");
  const statusLamp = document.getElementById("status-lamp");
  const statusLabel = document.getElementById("status-label");
  const logBody = document.getElementById("log-body");
  const connectionStatus = document.getElementById("connection-status");
  const scopeCanvas = document.getElementById("scope");

  let socket = null;
  let shouldRun = true;
  let useHttpPolling = false;
  let pollTimer = null;
  let wsFailCount = 0;
  const WS_FAILS_BEFORE_HTTP = 2;
  let reconnectDelayMs = INITIAL_RECONNECT_MS;
  let reconnectTimer = null;
  let appearance = {
    layout: "auto",
    density: "normal",
    log_mode: "mirror_app",
    font_size_px: 12,
  };
  let snapshot = null;
  let scopeState = { level: 0, listening: false, speaking: false, muted: false };
  let scopeTimer = 0;
  let smoothedLevel = 0;
  let controlPending = false;
  let controlPendingTimer = null;
  let lastRenderedLogKey = "";

  function wsURL() {
    const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
    return proto + "//" + window.location.host + "/ws";
  }

  function sendControl(action, payload) {
    if (useHttpPolling) {
      fetch("/api/overlay/control", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ action: action, payload: payload }),
      }).catch(function (e) {
        console.error("control failed", e);
      });
      return;
    }
    if (!socket || socket.readyState !== WebSocket.OPEN) {
      return;
    }
    const msg = { type: "control", action: action };
    if (payload !== undefined) {
      msg.payload = payload;
    }
    socket.send(JSON.stringify(msg));
  }

  function scopeLabel(listening, speaking, muted) {
    if (!listening) return "STANDBY";
    if (muted) return "MUTED";
    if (speaking) return "VOICE";
    return "MONITOR";
  }

  function pipelineView(status) {
    if (status === "Running") {
      return { label: "RUNNING", light: "green" };
    }
    if (status && typeof status === "object" && status.Error) {
      return { label: "ERROR", light: "red" };
    }
    return { label: "IDLE", light: "yellow" };
  }

  function logLineClass(category, eventType) {
    if (category === "Error") return "log-error";
    if (category === "Command") {
      return eventType === PIPELINE_EVENT_TYPE.commandBlocked
        ? "log-blocked"
        : "log-cmd";
    }
    if (category === "Stt") {
      return eventType === PIPELINE_EVENT_TYPE.partialText
        ? "log-partial"
        : "log-stt";
    }
    return "log-event";
  }

  function setControlsPending(pending) {
    controlPending = pending;
    btnComms.disabled = pending;
    btnVoice.disabled = pending;
    if (controlPendingTimer !== null) {
      window.clearTimeout(controlPendingTimer);
      controlPendingTimer = null;
    }
    if (pending) {
      controlPendingTimer = window.setTimeout(function () {
        setControlsPending(false);
      }, CONTROL_PENDING_TIMEOUT_MS);
    }
  }

  function applyAppearance(config) {
    if (!config) return;
    appearance = { ...appearance, ...config };
    const layout =
      params.get("layout") ||
      (appearance.layout === "vertical"
        ? "vertical"
        : appearance.layout === "horizontal"
          ? "horizontal"
          : "auto");
    const density = params.get("density") || appearance.density || "normal";
    dock.dataset.layout = layout;
    dock.dataset.density = density;
    const fontPx = Number.parseInt(params.get("font_size_px") || "", 10);
    if (Number.isFinite(fontPx) && fontPx >= 9 && fontPx <= 24) {
      document.documentElement.style.setProperty("--dock-font-size", fontPx + "px");
    } else if (appearance.font_size_px) {
      document.documentElement.style.setProperty(
        "--dock-font-size",
        appearance.font_size_px + "px"
      );
    }
    const filtersLocked = appearance.log_mode === "stream" || appearance.log_mode === "debug";
    document.querySelectorAll(".filter-toggle").forEach(function (el) {
      el.classList.toggle("disabled", filtersLocked);
    });
  }

  function setConnectionText(text, isError) {
    connectionStatus.textContent = text;
    connectionStatus.classList.toggle("is-error", Boolean(isError));
  }

  function updateControls(snap) {
    if (!snap) return;
    const idle = snap.status === "Idle";
    const view = pipelineView(snap.status);
    statusLabel.textContent = view.label;
    statusLamp.className = "light light-" + view.light;

    btnComms.textContent = idle ? "START COMMS" : "STOP COMMS";
    btnComms.className =
      "btn-physical " + (idle ? "btn-start" : "btn-stop");

    const armed = snap.voice_input_enabled;
    btnVoice.className =
      "btn-physical channel-gate " + (armed ? "armed" : "muted");
    voiceLabel.textContent = armed ? "VOICE ARMED" : "MUTED";
    voiceLamp.className = "light " + (armed ? "light-green" : "light-yellow");

    const running = snap.status === "Running";
    const micOk = snap.stages && snap.stages.mic === "Ok";
    const vadOk = snap.stages && snap.stages.vad === "Ok";
    scopeState = {
      level: snap.metrics ? snap.metrics.audio_level : 0,
      listening: running && micOk,
      speaking: vadOk,
      muted: !armed,
    };
  }

  function syncFilterToggles(filter) {
    if (!filter) return;
    document.querySelectorAll(".filter-toggle").forEach(function (el) {
      const key = el.dataset.filter;
      if (!key) return;
      el.classList.toggle("active", Boolean(filter[key]));
    });
  }

  function logRenderKey(snap) {
    const events = snap.events || [];
    if (!events.length) {
      return "0";
    }
    return events.length + ":" + events[events.length - 1].id;
  }

  function isLogPinnedToBottom() {
    if (logBody.scrollHeight <= logBody.clientHeight + 1) {
      return true;
    }
    return (
      logBody.scrollHeight - logBody.clientHeight - logBody.scrollTop <=
      SCROLL_PIN_THRESHOLD
    );
  }

  function renderLog(snap) {
    if (!snap) return;
    const key = logRenderKey(snap);
    if (key === lastRenderedLogKey) {
      return;
    }
    const firstRender = lastRenderedLogKey === "";
    lastRenderedLogKey = key;

    const pinned = firstRender || isLogPinnedToBottom();
    const savedScrollTop = logBody.scrollTop;
    const devEnabled = snap.dev_enabled;
    logBody.innerHTML = "";
    (snap.events || []).forEach(function (line) {
      const div = document.createElement("div");
      const canReport =
        devEnabled && line.event && line.event.type === PIPELINE_EVENT_TYPE.finalText;
      div.className =
        "log-line " +
        logLineClass(line.category, line.event ? line.event.type : "") +
        (canReport ? " stt-reportable" : "");
      if (canReport) {
        div.title = "Click to save an STT problem report";
        div.addEventListener("click", function () {
          sendControl("report_stt_issue", { event_id: line.id });
        });
      }
      if (canReport) {
        const marker = document.createElement("span");
        marker.className = "stt-issue-marker";
        marker.textContent = "!";
        div.appendChild(marker);
      }
      div.appendChild(document.createTextNode(line.formatted));
      logBody.appendChild(div);
    });
    if (pinned) {
      logBody.scrollTop = logBody.scrollHeight;
    } else {
      const maxScroll = Math.max(0, logBody.scrollHeight - logBody.clientHeight);
      logBody.scrollTop = Math.min(savedScrollTop, maxScroll);
    }
  }

  function applySnapshot(snap) {
    snapshot = snap;
    updateControls(snap);
    syncFilterToggles(snap.event_filter);
    renderLog(snap);
    setControlsPending(false);
  }

  function drawScope() {
    const canvas = scopeCanvas;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const state = scopeState;
    const dpr = window.devicePixelRatio || 1;
    const width = Math.max(1, canvas.clientWidth);
    const height = Math.max(1, canvas.clientHeight);
    const pixelWidth = Math.round(width * dpr);
    const pixelHeight = Math.round(height * dpr);

    if (canvas.width !== pixelWidth || canvas.height !== pixelHeight) {
      canvas.width = pixelWidth;
      canvas.height = pixelHeight;
    }

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);

    const time = performance.now() / 1000;
    const targetLevel = state.listening
      ? Math.min(1, Math.max(0, state.level))
      : 0;
    smoothedLevel += (targetLevel - smoothedLevel) * (state.speaking ? 0.32 : 0.16);
    const energy = Math.max(smoothedLevel, state.speaking ? 0.22 : 0);

    ctx.fillStyle = COLORS.surface;
    ctx.fillRect(0, 0, width, height);
    ctx.strokeStyle = COLORS.border;
    ctx.lineWidth = 1;
    ctx.strokeRect(0.5, 0.5, width - 1, height - 1);

    const screen = { x: 5.5, y: 4.5, w: width - 11, h: height - 9 };
    ctx.fillStyle = COLORS.console;
    ctx.fillRect(screen.x, screen.y, screen.w, screen.h);
    ctx.strokeStyle = COLORS.amberDim;
    ctx.strokeRect(screen.x, screen.y, screen.w, screen.h);

    const signal = !state.listening
      ? COLORS.textDim
      : state.muted
        ? COLORS.amber
        : state.speaking
          ? COLORS.green
          : COLORS.greenDim;
    const scope = {
      x: screen.x + 8,
      y: screen.y + 3,
      w: screen.w - 16,
      h: screen.h - 6,
    };
    const centerY = scope.y + scope.h / 2;
    const amplitude = scope.h * (0.08 + energy * 0.44);

    ctx.beginPath();
    for (let i = 0; i < 96; i += 1) {
      const t = i / 95;
      const x = scope.x + scope.w * t;
      const carrier =
        Math.sin(t * 42 + time * 7) * 0.55 +
        Math.sin(t * 83 - time * 4.2) * 0.3 +
        Math.cos(t * 131 + time * 2.1) * 0.15;
      const envelope = 0.55 + 0.45 * Math.abs(Math.sin(t * Math.PI * 2));
      const y = centerY - carrier * envelope * amplitude;
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = signal;
    ctx.lineWidth = 1.4;
    ctx.stroke();

    ctx.font = "8px MechMono, Consolas, monospace";
    ctx.textBaseline = "top";
    ctx.fillStyle = COLORS.amber;
    ctx.fillText("VOICE CARRIER", screen.x + 5, screen.y + 1);
    ctx.fillStyle = signal;
    ctx.textAlign = "right";
    ctx.fillText(
      scopeLabel(state.listening, state.speaking, state.muted),
      screen.x + screen.w - 5,
      screen.y + 1
    );
    ctx.textAlign = "left";

    scopeTimer = window.setTimeout(drawScope, state.listening ? 33 : 250);
  }

  function handleSocketMessage(event) {
    let msg;
    try {
      msg = JSON.parse(event.data);
    } catch (_e) {
      return;
    }
    if (msg.type === "hello") {
      applyAppearance(msg.config);
      return;
    }
    if (msg.type === "snapshot" && msg.payload) {
      applySnapshot(msg.payload);
    }
  }

  function clearReconnectTimer() {
    if (reconnectTimer !== null) {
      window.clearTimeout(reconnectTimer);
      reconnectTimer = null;
    }
  }

  function startHttpPolling() {
    if (useHttpPolling && pollTimer !== null) {
      return;
    }
    useHttpPolling = true;
    if (socket) {
      socket.onopen = null;
      socket.onclose = null;
      socket.onerror = null;
      socket.onmessage = null;
      socket.close();
      socket = null;
    }
    setConnectionText("Polling", false);

    const poll = async function () {
      if (!shouldRun) return;
      try {
        const cfgRes = await fetch("/api/overlay/config");
        if (cfgRes.ok) {
          applyAppearance(await cfgRes.json());
        }
        const snapRes = await fetch("/api/overlay/snapshot");
        if (snapRes.ok) {
          applySnapshot(await snapRes.json());
          setConnectionText("Polling", false);
        } else {
          setConnectionText("Offline", true);
        }
      } catch (_e) {
        setConnectionText("Offline", true);
      }
      const delay = snapshot && snapshot.status === "Running" ? 33 : 250;
      pollTimer = window.setTimeout(function () {
        pollTimer = null;
        poll();
      }, delay);
    };

    poll();
  }

  function scheduleReconnect() {
    if (!shouldRun) return;
    wsFailCount += 1;
    if (wsFailCount >= WS_FAILS_BEFORE_HTTP) {
      startHttpPolling();
      return;
    }
    setConnectionText("Reconnecting…", true);
    clearReconnectTimer();
    reconnectTimer = window.setTimeout(function () {
      reconnectTimer = null;
      connect();
    }, reconnectDelayMs);
    reconnectDelayMs = Math.min(reconnectDelayMs * 2, MAX_RECONNECT_MS);
  }

  function connect() {
    clearReconnectTimer();
    if (!shouldRun) return;

    if (socket) {
      socket.onopen = null;
      socket.onclose = null;
      socket.onerror = null;
      socket.onmessage = null;
      socket.close();
      socket = null;
    }

    socket = new WebSocket(wsURL());
    socket.addEventListener("open", function () {
      wsFailCount = 0;
      reconnectDelayMs = INITIAL_RECONNECT_MS;
      setConnectionText("Connected", false);
    });
    socket.addEventListener("message", handleSocketMessage);
    socket.addEventListener("close", scheduleReconnect);
    socket.addEventListener("error", function () {
      socket.close();
    });
  }

  function sampleSnapshot() {
    return {
      status: "Running",
      stages: { mic: "Ok", vad: "Ok", stt: "Ok", input: "Ok" },
      metrics: { audio_level: 0.45, avg_latency_ms: 120 },
      events: [
        {
          id: 1,
          formatted: "[Final] огонь  (95ms)",
          category: "Stt",
          event: { type: "final_text", text: "огонь", latency_ms: 95 },
        },
        {
          id: 2,
          formatted: "[Executed] fire_weapon → tap f",
          category: "Command",
          event: {
            type: "command_executed",
            schema_id: "fire_weapon",
            action: "tap f",
          },
        },
      ],
      event_filter: {
        audio: true,
        speech: true,
        stt: true,
        command: true,
        error: true,
      },
      dev_enabled: false,
      voice_input_enabled: true,
      revision: 1,
    };
  }

  btnComms.addEventListener("click", function () {
    if (samplePreview || controlPending) return;
    if (!snapshot) return;
    setControlsPending(true);
    sendControl(snapshot.status === "Idle" ? "start_listening" : "stop_listening");
  });

  btnVoice.addEventListener("click", function () {
    if (samplePreview || controlPending) return;
    setControlsPending(true);
    sendControl("toggle_voice_input");
  });

  document.querySelectorAll(".filter-toggle").forEach(function (el) {
    el.addEventListener("click", function () {
      if (samplePreview || !snapshot || !snapshot.event_filter) return;
      if (appearance.log_mode === "stream" || appearance.log_mode === "debug") {
        return;
      }
      const key = el.dataset.filter;
      if (!key) return;
      const next = { ...snapshot.event_filter, [key]: !snapshot.event_filter[key] };
      sendControl("persist_event_log_filter", { filter: next });
    });
  });

  window.addEventListener("beforeunload", function () {
    shouldRun = false;
    clearReconnectTimer();
    if (pollTimer !== null) {
      window.clearTimeout(pollTimer);
    }
    window.clearTimeout(scopeTimer);
    if (socket) socket.close();
  });

  if (typeof ResizeObserver !== "undefined") {
    new ResizeObserver(function () {
      window.clearTimeout(scopeTimer);
      drawScope();
    }).observe(scopeCanvas);
  }

  drawScope();

  if (samplePreview) {
    applyAppearance({
      layout: params.get("layout") || "vertical",
      density: params.get("density") || "normal",
      log_mode: "mirror_app",
      font_size_px: 12,
    });
    applySnapshot(sampleSnapshot());
    setConnectionText("Preview sample", false);
  } else {
    connect();
  }
})();
