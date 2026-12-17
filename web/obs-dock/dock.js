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
  const STT_REPORT_FLASH_MS = 2400;
  const scopeDraw = window.MechScopeDraw;

  const params = new URLSearchParams(window.location.search);
  const samplePreview = params.get("preview") === "sample";

  const dock = document.getElementById("dock");
  const btnComms = document.getElementById("btn-comms");
  const btnVoice = document.getElementById("btn-voice");
  const voiceLabel = document.getElementById("voice-label");
  const voiceState = document.getElementById("voice-state");
  const voiceLamp = document.getElementById("voice-lamp");
  const statusLamp = document.getElementById("status-lamp");
  const statusLabel = document.getElementById("status-label");
  const commsAction = document.getElementById("comms-action");
  const logBody = document.getElementById("log-body");
  const connectionStatus = document.getElementById("connection-status");
  const scopeCanvas = document.getElementById("scope");

  let socket = null;
  let shouldRun = true;
  let useHttpPolling = false;
  let pollTimer = null;
  let wsFailCount = 0;
  const WS_FAILS_BEFORE_HTTP = 2;
  const WS_RETRY_WHILE_POLLING_MS = 15000;
  let reconnectDelayMs = INITIAL_RECONNECT_MS;
  let reconnectTimer = null;
  let wsRetryTimer = null;
  let appearance = {
    layout: "auto",
    density: "normal",
    log_mode: "mirror_app",
    font_size_px: 12,
  };
  let snapshot = null;
  let scopeState = { level: 0, listening: false, speaking: false, muted: false };
  let scopeDrawState = scopeDraw.createState();
  let scopeFrameId = 0;
  let controlPending = false;
  let controlPendingTimer = null;
  let lastRenderedLogKey = "";
  const reportedSttEvents = new Set();
  let connectionFlashTimer = null;
  let connectionBaseText = "Connecting…";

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
    return scopeDraw.scopeLabel(listening, speaking, muted);
  }

  function flashConnectionStatus(text) {
    if (connectionFlashTimer !== null) {
      window.clearTimeout(connectionFlashTimer);
    }
    setConnectionText(text, false);
    connectionStatus.classList.add("is-flash");
    connectionFlashTimer = window.setTimeout(function () {
      connectionFlashTimer = null;
      connectionStatus.classList.remove("is-flash");
      setConnectionText(connectionBaseText, connectionStatus.classList.contains("is-error"));
    }, STT_REPORT_FLASH_MS);
  }

  function markSttReported(eventId, lineEl) {
    reportedSttEvents.add(eventId);
    if (!lineEl) return;
    lineEl.classList.remove("stt-reportable");
    lineEl.classList.add("stt-reported");
    lineEl.removeAttribute("title");
    const marker = lineEl.querySelector(".stt-issue-marker");
    if (marker) {
      marker.textContent = "✓";
      marker.classList.add("stt-issue-marker--saved");
    }
  }

  function submitSttReport(eventId, lineEl) {
    if (reportedSttEvents.has(eventId)) return;
    markSttReported(eventId, lineEl);
    sendControl("report_stt_issue", { event_id: eventId });
    flashConnectionStatus("Report saved");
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
    if (connectionFlashTimer === null) {
      connectionBaseText = text;
    }
    connectionStatus.textContent = text;
    connectionStatus.classList.toggle("is-error", Boolean(isError));
  }

  function updateControls(snap) {
    if (!snap) return;
    const idle = snap.status === "Idle";
    const view = pipelineView(snap.status);
    statusLabel.textContent = view.label;
    statusLamp.className = "light light-" + view.light;
    commsAction.textContent = idle ? "START COMMS" : "STOP COMMS";
    btnComms.className =
      "btn-physical compound-control " + (idle ? "btn-start" : "btn-stop");
    btnComms.setAttribute("aria-pressed", String(!idle));
    btnComms.title = idle
      ? "Pipeline idle — start comms"
      : "Pipeline " + view.label.toLowerCase() + " — stop comms";

    const relay = document.getElementById("btn-relay");
    relay.hidden = !snap.relay;
    if (snap.relay) {
      const ru = snap.relay.language === "ru";
      const status = snap.relay.ready ? (ru ? "Готов" : "Ready")
        : snap.relay.connected ? (ru ? "ИИ не готов" : "AI unavailable") : (ru ? "Нет связи" : "Offline");
      relay.textContent = "CommRelay · " + status + " · " + (snap.relay.muted
        ? (ru ? "На паузе" : "Muted") : (ru ? "Остановить отправку" : "Mute dialogue"));
      relay.disabled = snap.relay.muted || samplePreview;
    }
    const armed = snap.voice_input_enabled;
    btnVoice.className =
      "btn-physical compound-control voice-control " + (armed ? "armed" : "muted");
    btnVoice.setAttribute("aria-pressed", String(armed));
    voiceLabel.textContent = armed ? "VOICE ARMED" : "VOICE MUTED";
    voiceState.textContent = armed ? "OUTPUT ENABLED" : "OUTPUT BLOCKED";
    voiceLamp.className = "light " + (armed ? "light-green" : "light-yellow");

    const running = snap.status === "Running";
    const micOk = snap.stages && snap.stages.mic === "Ok";
    const vadOk = snap.stages && snap.stages.vad === "Ok";
    const level = snap.metrics ? Number(snap.metrics.audio_level) || 0 : 0;
    scopeState = {
      level: level,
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
    const events = snap.events || [];
    events.forEach(function (line) {
      const div = document.createElement("div");
      const reported = reportedSttEvents.has(line.id);
      const canReport =
        !reported &&
        devEnabled &&
        line.event &&
        line.event.type === PIPELINE_EVENT_TYPE.finalText;
      div.className =
        "log-line " +
        logLineClass(line.category, line.event ? line.event.type : "") +
        (reported ? " stt-reported" : canReport ? " stt-reportable" : "");
      if (canReport) {
        div.title = "Click to save an STT problem report";
        div.addEventListener("click", function () {
          submitSttReport(line.id, div);
        });
      }
      if (canReport || reported) {
        const marker = document.createElement("span");
        marker.className =
          "stt-issue-marker" + (reported ? " stt-issue-marker--saved" : "");
        marker.textContent = reported ? "✓" : "!";
        div.appendChild(marker);
      }
      div.appendChild(document.createTextNode(line.formatted));
      logBody.appendChild(div);
    });
    if (events.length === 0) {
      const empty = document.createElement("div");
      empty.className = "console-empty";
      empty.innerHTML = "NO SIGNAL TRAFFIC<small>START COMMS TO RECEIVE PIPELINE EVENTS</small>";
      logBody.appendChild(empty);
    }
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

  function drawScopeFrame(nowMs) {
    const canvas = scopeCanvas;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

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
    scopeDraw.draw(ctx, width, height, scopeState, scopeDrawState, nowMs);
    if (shouldRun) {
      scopeFrameId = window.requestAnimationFrame(drawScopeFrame);
    }
  }

  function startScopeLoop() {
    window.cancelAnimationFrame(scopeFrameId);
    scopeFrameId = window.requestAnimationFrame(drawScopeFrame);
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

  function clearWsRetryTimer() {
    if (wsRetryTimer !== null) {
      window.clearTimeout(wsRetryTimer);
      wsRetryTimer = null;
    }
  }

  // While degraded to HTTP polling, keep probing for the WebSocket so a
  // transient drop does not strand the dock on polling forever.
  function scheduleWsRetryWhilePolling() {
    clearWsRetryTimer();
    wsRetryTimer = window.setTimeout(function () {
      wsRetryTimer = null;
      if (!shouldRun || !useHttpPolling) return;
      connect();
    }, WS_RETRY_WHILE_POLLING_MS);
  }

  function stopHttpPolling() {
    if (!useHttpPolling) return;
    useHttpPolling = false;
    clearWsRetryTimer();
    if (pollTimer !== null) {
      window.clearTimeout(pollTimer);
      pollTimer = null;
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
    if (useHttpPolling) {
      // A background WS probe failed; stay on polling and try again later.
      scheduleWsRetryWhilePolling();
      return;
    }
    wsFailCount += 1;
    if (wsFailCount >= WS_FAILS_BEFORE_HTTP) {
      startHttpPolling();
      scheduleWsRetryWhilePolling();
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
      // A probe that succeeded while polling takes over the live feed.
      stopHttpPolling();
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

  document.getElementById("btn-relay").addEventListener("click", function () {
    if (!samplePreview) sendControl("mute_dialogue");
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
    clearWsRetryTimer();
    if (pollTimer !== null) {
      window.clearTimeout(pollTimer);
    }
    if (connectionFlashTimer !== null) {
      window.clearTimeout(connectionFlashTimer);
    }
    window.cancelAnimationFrame(scopeFrameId);
    if (socket) socket.close();
  });

  if (typeof ResizeObserver !== "undefined") {
    new ResizeObserver(function () {
      startScopeLoop();
    }).observe(scopeCanvas);
  }

  startScopeLoop();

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
