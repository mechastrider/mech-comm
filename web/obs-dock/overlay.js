(function () {
  "use strict";

  const INITIAL_RECONNECT_MS = 1000;
  const MAX_RECONNECT_MS = 30000;
  const WS_FAILS_BEFORE_HTTP = 2;
  const WS_RETRY_WHILE_POLLING_MS = 15000;
  const scopeDraw = window.MechScopeDraw;

  const params = new URLSearchParams(window.location.search);
  const samplePreview = params.get("preview") === "sample";

  const canvas = document.getElementById("waveform");

  let socket = null;
  let shouldRun = true;
  let useHttpPolling = false;
  let pollTimer = null;
  let wsFailCount = 0;
  let reconnectDelayMs = INITIAL_RECONNECT_MS;
  let reconnectTimer = null;
  let wsRetryTimer = null;
  let scopeState = { level: 0, listening: false, speaking: false, muted: false };
  let scopeDrawState = scopeDraw.createState();
  let scopeFrameId = 0;

  function wsURL() {
    const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
    return proto + "//" + window.location.host + "/ws";
  }

  function syncScopeClasses(state) {
    canvas.classList.toggle("listening", state.listening);
    canvas.classList.toggle("speaking", state.speaking);
    canvas.classList.toggle("standby", !state.listening);
  }

  function updateScopeState(snap) {
    if (!snap) return;
    const running = snap.status === "Running";
    const micOk = snap.stages && snap.stages.mic === "Ok";
    const vadOk = snap.stages && snap.stages.vad === "Ok";
    scopeState = {
      level: snap.metrics ? snap.metrics.audio_level : 0,
      listening: running && micOk,
      speaking: vadOk,
      muted: !snap.voice_input_enabled,
    };
    syncScopeClasses(scopeState);
  }

  function drawScopeFrame(nowMs) {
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
    if (msg.type === "snapshot" && msg.payload) {
      updateScopeState(msg.payload);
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
  // transient drop does not strand the overlay on polling forever.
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

    const poll = async function () {
      if (!shouldRun) return;
      try {
        const snapRes = await fetch("/api/overlay/snapshot");
        if (snapRes.ok) {
          updateScopeState(await snapRes.json());
        }
      } catch (_e) {
        /* offline */
      }
      const delay = scopeState.listening ? 33 : 250;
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
      scheduleWsRetryWhilePolling();
      return;
    }
    wsFailCount += 1;
    if (wsFailCount >= WS_FAILS_BEFORE_HTTP) {
      startHttpPolling();
      scheduleWsRetryWhilePolling();
      return;
    }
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
      stopHttpPolling();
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
      voice_input_enabled: true,
      revision: 1,
    };
  }

  window.addEventListener("beforeunload", function () {
    shouldRun = false;
    clearReconnectTimer();
    clearWsRetryTimer();
    if (pollTimer !== null) {
      window.clearTimeout(pollTimer);
    }
    window.cancelAnimationFrame(scopeFrameId);
    if (socket) socket.close();
  });

  if (typeof ResizeObserver !== "undefined") {
    new ResizeObserver(function () {
      startScopeLoop();
    }).observe(canvas);
  }

  startScopeLoop();

  if (samplePreview) {
    updateScopeState(sampleSnapshot());
  } else {
    connect();
  }
})();
