// ====== ELEMENT REFERENCES ======
const tempDisplay = document.getElementById('temperature-value');
const humDisplay = document.getElementById('humidity-value');
const moistDisplay = document.getElementById('moisture-value');
const thresholdInput = document.getElementById('moisture-threshold');
const thresholdButton = document.getElementById('set-threshold');
const autoToggle = document.getElementById('auto-watering-toggle');
const chartCtx = document.getElementById('sensorChart');

// ====== CHART INITIALIZATION ======
const sensorChart = new Chart(chartCtx, {
  type: 'line',
  data: {
    labels: [],
    datasets: [
      {
        label: 'Temperature (°C)',
        borderColor: '#ff4b5c',
        data: [],
        fill: false,
        tension: 0.3,
      },
      {
        label: 'Humidity (%)',
        borderColor: '#007bff',
        data: [],
        fill: false,
        tension: 0.3,
      },
      {
        label: 'Soil Moisture (%)',
        borderColor: '#28a745',
        data: [],
        fill: false,
        tension: 0.3,
      }
    ]
  },
  options: {
    responsive: true,
    animation: { duration: 300 },
    scales: {
      x: { display: false },
      y: { beginAtZero: true, max: 100 }
    },
    plugins: { legend: { position: 'bottom' } }
  }
});

// ====== UPDATE FUNCTION ======
async function updateDashboard() {
  try {
    const response = await fetch('/api/data');
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const data = await response.json();

    tempDisplay.textContent = `${data.temperature.toFixed(1)} °C`;
    humDisplay.textContent = `${data.humidity.toFixed(1)} %`;
    moistDisplay.textContent = `${data.soil_moisture.toFixed(1)} %`;

    const maxPoints = 20;
    sensorChart.data.labels.push('');
    if (sensorChart.data.labels.length > maxPoints) sensorChart.data.labels.shift();

    sensorChart.data.datasets[0].data.push(data.temperature);
    sensorChart.data.datasets[1].data.push(data.humidity);
    sensorChart.data.datasets[2].data.push(data.soil_moisture);
    sensorChart.data.datasets.forEach(ds => {
      if (ds.data.length > maxPoints) ds.data.shift();
    });
    sensorChart.update();
  } catch (error) {
    console.error("Could not fetch sensor data:", error);
  }
}

// send settings payload helper
async function sendSettings(payload) {
  try {
    const res = await fetch('/api/din', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload)
    });
    return res.ok;
  } catch (err) {
    console.error('Error sending settings:', err);
    return false;
  }
}

// ====== THRESHOLD SENDER ======
thresholdButton.addEventListener('click', async () => {
  const thresholdValue = parseFloat(thresholdInput.value);
  if (isNaN(thresholdValue) || thresholdValue < 0 || thresholdValue > 100) {
    alert('Please enter a valid value between 0 and 100.');
    return;
  }
  const ok = await sendSettings({ min_moisture: thresholdValue });
  if (ok) alert(`✅ Minimum soil moisture set to ${thresholdValue}%`);
  else alert('❌ Failed to send threshold to server.');
});

// ====== AUTO TOGGLE SENDER ======
autoToggle.addEventListener('change', async () => {
  const enabled = autoToggle.checked;
  setToggleState(enabled);
});

// keep sensorChart responsive on orientation/resize
function safeResizeChart() {
  try { sensorChart.resize(); } catch (e) { /* ignore */ }
}
window.addEventListener('resize', safeResizeChart);
window.addEventListener('orientationchange', () => setTimeout(safeResizeChart, 250));

// small UX: disable UI while waiting for server response to avoid spuriously toggling
async function setToggleState(enabled) {
  autoToggle.disabled = true;
  const ok = await sendSettings({ irrigation_enabled: enabled });
  autoToggle.disabled = false;
  if (!ok) {
    alert('❌ Failed to update auto-watering state.');
    autoToggle.checked = !enabled; // revert
  }
}

// ====== INITIAL SETTINGS LOAD ======
async function loadSettings() {
  try {
    const res = await fetch('/api/settings');
    if (!res.ok) return;
    const s = await res.json();
    thresholdInput.value = s.min_moisture;
    autoToggle.checked = !!s.irrigation_enabled;
  } catch (e) {
    console.warn('Failed to load settings', e);
  }
}

// ====== AUTO UPDATE ======
loadSettings();
updateDashboard();
setInterval(updateDashboard, 3000);

// subscribe to server-sent settings updates
const es = new EventSource('/api/updates');
es.addEventListener('open', () => console.log('SSE connected'));
es.addEventListener('error', (e) => console.error('SSE error', e));
es.addEventListener('message', (ev) => {
  try {
    const s = JSON.parse(ev.data);
    thresholdInput.value = s.min_moisture;
    autoToggle.checked = !!s.irrigation_enabled;
  } catch (e) {
    console.warn('bad settings event', e);
  }
});
