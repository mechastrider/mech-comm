const micToggle = document.getElementById("mic-toggle");
const voiceToggle = document.getElementById("voice-toggle");
const statusText = document.getElementById("status-text");
const vadText = document.getElementById("vad-text");
const metricsText = document.getElementById("metrics-text");
const audioLevel = document.getElementById("audio-level");
const logBox = document.getElementById("log");
const demoBtn = document.getElementById("demo-button");

function pushLog(line) {
  const now = new Date().toLocaleTimeString("ru-RU");
  const prefix = logBox.value.trim() === "" ? "" : "\n";
  logBox.value += `${prefix}[${now}] ${line}`;
  logBox.scrollTop = logBox.scrollHeight;
}

function setStatus() {
  statusText.textContent = micToggle.checked ? "Слушает" : "Остановлен";
  vadText.textContent = micToggle.checked ? "Тишина" : "Отключен";
}

function randomizeMetrics() {
  if (!micToggle.checked) {
    audioLevel.value = 0;
    metricsText.textContent = "От начала: - ms | От конца: - ms";
    return;
  }
  const level = Math.floor((Math.random() * 0.6 + 0.1) * 100);
  audioLevel.value = level;
  const start = Math.floor(Math.random() * 220) + 120;
  const end = Math.floor(Math.random() * 120) + 40;
  metricsText.textContent = `От начала: ${start} ms | От конца: ${end} ms`;
}

micToggle.addEventListener("change", () => {
  setStatus();
  pushLog(micToggle.checked ? "Микрофон включен" : "Микрофон выключен");
});

voiceToggle.addEventListener("change", () => {
  pushLog(
    voiceToggle.checked ? "Голосовой ввод включен" : "Голосовой ввод выключен"
  );
});

setStatus();
setInterval(randomizeMetrics, 600);

async function invokeDemo() {
  const { invoke } = window.__TAURI__.tauri;
  return invoke("demo_key_press");
}

demoBtn.addEventListener("click", async () => {
  demoBtn.disabled = true;
  pushLog("Demo key press запущен: ждем 3 секунды...");
  try {
    await invokeDemo();
    pushLog("Demo key press отправлен в backend");
  } catch (err) {
    pushLog(`Ошибка demo key press: ${String(err)}`);
  } finally {
    demoBtn.disabled = false;
  }
});

window.__TAURI__.event.listen("demo-finished", () => {
  pushLog("Demo key press выполнен: W удержан 1с, пробел нажат");
});
