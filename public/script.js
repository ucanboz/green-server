// ====== CONFIGURATION ======
const SIMULATE_DATA = false;
const API_URL = "/api";
const MAX_CHART_POINTS = 30; // Max data points to show

// ====== ELEMENT REFERENCES ======
const tempDisplay = document.getElementById("temperature-value");
const humDisplay = document.getElementById("humidity-value");
const moistDisplay = document.getElementById("moisture-value");
const waterLevelDisplay = document.getElementById("water-level-value");
const moistureCard = document.getElementById("moisture-card");
const thresholdInput = document.getElementById("moisture-threshold");
const thresholdValueDisplay = document.getElementById("threshold-value");
const autoToggle = document.getElementById("auto-watering-toggle");
const chartCtx = document.getElementById("sensorChart").getContext("2d");
const toastContainer = document.getElementById("toast-container");

// ====== STATE ======
let isInitialLoad = true;

// ====== CHART.JS INITIALIZATION ======
const chartData = {
  datasets: [
    {
      label: " Temperature (°C) ",
      borderColor: "#ef4444",
      data: [],
      fill: false,
      tension: 0.4,
      borderWidth: 2,
      pointRadius: 0,
    },
    {
      label: " Humidity (%) ",
      borderColor: "#3b82f6",
      data: [],
      fill: false,
      tension: 0.4,
      borderWidth: 2,
      pointRadius: 0,
    },
    {
      label: " Soil Moisture (%) ",
      borderColor: "#22c55e",
      data: [],
      fill: false,
      tension: 0.4,
      borderWidth: 2,
      pointRadius: 0,
    },
  ],
};

const sensorChart = new Chart(chartCtx, {
  type: "line",
  data: chartData,
  options: {
    responsive: true,
    maintainAspectRatio: false,
    animation: { duration: 300, easing: "linear" },
    scales: {
      x: {
        type: "time",
        time: {
          unit: "second",
          displayFormats: {
            second: "HH:mm:ss",
          },
        },
        grid: {
          color: "transparent",
        },
        ticks: {
          color: "#9ca3b0",
          maxRotation: 0,
          autoSkip: true,
          maxTicksLimit: 4, // Reduced for more space
          padding: 10, // Added padding
        },
      },
      y: {
        grid: {
          color: "#374151",
        },
        ticks: {
          color: "#9ca3b0",
        },
      },
    },
    plugins: {
      legend: {
        position: "bottom",
        labels: {
          color: "#9ca3b0",
          usePointStyle: true,
          boxWidth: 8,
        },
      },
      tooltip: {
        mode: "index",
        intersect: false,
        backgroundColor: "#111827",
        borderColor: "#374151",
        borderWidth: 1,
      },
    },
    interaction: {
      mode: "index",
      intersect: false,
    },
  },
});

// ====== TOAST NOTIFICATION FUNCTION ======
function showToast(message, type = "success") {
  const toast = document.createElement("div");
  toast.className = `toast ${type}`;
  toast.textContent = message;
  toastContainer.appendChild(toast);
  setTimeout(() => {
    toast.remove();
  }, 3000);
}

// ====== HELPER FUNCTIONS ======
function checkSoilMoistureWarning() {
  const currentMoisture = parseFloat(moistDisplay.textContent);
  const threshold = parseFloat(thresholdInput.value);

  if (isNaN(currentMoisture) || isNaN(threshold)) {
    return;
  }

  if (currentMoisture < threshold) {
    moistureCard.classList.add("is-low");
  } else {
    moistureCard.classList.remove("is-low");
  }
}

// ====== DATA & API FUNCTIONS ======

function updateUI(data) {
  // On first data load, remove the loading animation
  if (isInitialLoad) {
    document.body.classList.remove("is-loading");
    isInitialLoad = false;
  }

  const timestamp = new Date(); // Use client time for simulation

  // Update metric cards
  tempDisplay.textContent = `${data.temperature.toFixed(1)} °C`;
  humDisplay.textContent = `${data.humidity.toFixed(1)} %`;
  moistDisplay.textContent = `${data.soil_moisture.toFixed(1)} %`;

  // Update water level gauge and text
  waterLevelDisplay.textContent = `${data.water_level.toFixed(1)} %`;

  // Add new data to chart
  chartData.datasets[0].data.push({ x: timestamp, y: data.temperature });
  chartData.datasets[1].data.push({ x: timestamp, y: data.humidity });
  chartData.datasets[2].data.push({ x: timestamp, y: data.soil_moisture });

  // Remove old data
  while (chartData.datasets[0].data.length > MAX_CHART_POINTS) {
    chartData.datasets.forEach((dataset) => dataset.data.shift());
  }

  sensorChart.update();
  checkSoilMoistureWarning();
}

async function fetchSensorData() {
  try {
    const response = await fetch(`${API_URL}/data`);
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const data = await response.json();
    updateUI(data); // data should include { temperature, humidity, ... }
  } catch (error) {
    console.error("Could not fetch sensor data:", error);
    if (isInitialLoad) document.body.classList.remove("is-loading"); // Stop loading on error
  }
}

async function loadSettings() {
  try {
    const res = await fetch(`${API_URL}/settings`);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const s = await res.json(); // s = { min_moisture, irrigation_enabled }

    thresholdInput.value = s.min_moisture;
    thresholdValueDisplay.textContent = `${s.min_moisture} %`;
    autoToggle.checked = !!s.irrigation_enabled;
  } catch (e) {
    console.warn("Failed to load settings", e);
    // Use defaults if load fails
    thresholdValueDisplay.textContent = `30 %`;
    thresholdInput.value = 30;
  } finally {
    // Enable controls after loading
    thresholdInput.disabled = false;
    autoToggle.disabled = false;
    checkSoilMoistureWarning();
  }
}

async function sendSettings(payload) {
  try {
    const res = await fetch(`${API_URL}/din`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    return res.ok;
  } catch (err) {
    console.error("Error sending settings:", err);
    return false;
  }
}

// ====== SIMULATION FUNCTIONS ======
let simData = {
  temperature: 22,
  humidity: 45,
  soil_moisture: 35,
  water_level: 80,
};
function simulateDataUpdate() {
  simData.temperature += (Math.random() - 0.5) * 0.5;
  simData.humidity += (Math.random() - 0.5) * 1;
  simData.soil_moisture += (Math.random() - 0.48) * 2; // Tend to change
  simData.water_level -= Math.random() * 0.1;

  simData.temperature = Math.max(18, Math.min(25, simData.temperature));
  simData.humidity = Math.max(40, Math.min(55, simData.humidity));
  simData.soil_moisture = Math.max(0, Math.min(100, simData.soil_moisture));
  simData.water_level = Math.max(0, Math.min(100, simData.water_level));

  updateUI(simData);
}

function simulateLoadSettings() {
  const initialMoisture = 30;
  thresholdInput.value = initialMoisture;
  thresholdValueDisplay.textContent = `${initialMoisture} %`;
  autoToggle.checked = true;

  // Enable controls
  thresholdInput.disabled = false;
  autoToggle.disabled = false;
  checkSoilMoistureWarning();
}

async function simulateSendSettings(payload) {
  await new Promise((resolve) => setTimeout(resolve, 500));
  console.log("Simulated settings send:", payload);
  return Math.random() > 0.1;
}

// ====== EVENT LISTENERS ======
thresholdInput.addEventListener("input", () => {
  thresholdValueDisplay.textContent = `${thresholdInput.value} %`;
});

thresholdInput.addEventListener("change", async () => {
  const thresholdValue = parseFloat(thresholdInput.value);
  const payload = { min_moisture: thresholdValue };

  thresholdInput.disabled = true; // Disable during send
  const ok = SIMULATE_DATA
    ? await simulateSendSettings(payload)
    : await sendSettings(payload);

  if (ok) {
    showToast(`Minimum soil moisture set to ${thresholdValue}%`, "success");
  } else {
    showToast("Failed to send threshold to server.", "error");
  }

  thresholdInput.disabled = false;
  checkSoilMoistureWarning();
});

autoToggle.addEventListener("change", async () => {
  const enabled = autoToggle.checked;
  autoToggle.disabled = true;
  const payload = { irrigation_enabled: enabled };

  const ok = SIMULATE_DATA
    ? await simulateSendSettings(payload)
    : await sendSettings(payload);

  if (ok) {
    showToast(`Auto-watering ${enabled ? "enabled" : "disabled"}`, "success");
  } else {
    showToast("Failed to update auto-watering state.", "error");
    autoToggle.checked = !enabled;
  }
  autoToggle.disabled = false;
});

// ====== INITIALIZATION ======
function initializeDashboard() {
  // Add loading class and disable controls
  document.body.classList.add("is-loading");
  thresholdInput.disabled = true;
  autoToggle.disabled = true;

  if (SIMULATE_DATA) {
    console.log("Dashboard running in simulation mode.");
    simulateLoadSettings();
    simulateDataUpdate();
    setInterval(simulateDataUpdate, 3000);
  } else {
    console.log("Dashboard running in live mode.");
    loadSettings();
    fetchSensorData();
    setInterval(fetchSensorData, 3000);

    // Subscribe to server-sent settings updates
    try {
      const es = new EventSource(`${API_URL}/updates`);
      es.addEventListener("open", () => console.log("SSE connected"));
      es.addEventListener("error", (e) => console.error("SSE error", e));
      es.addEventListener("message", (ev) => {
        try {
          const s = JSON.parse(ev.data);
          thresholdInput.value = s.min_moisture;
          thresholdValueDisplay.textContent = `${s.min_moisture} %`;
          autoToggle.checked = !!s.irrigation_enabled;
          checkSoilMoistureWarning();
          showToast("Settings updated from server!", "success");
        } catch (e) {
          console.warn("Bad settings event", e);
        }
      });
    } catch (e) {
      console.error("Could not initialize Server-Sent Events", e);
    }
  }
}

// Boot up
initializeDashboard();