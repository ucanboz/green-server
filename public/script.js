// ====== ELEMENT REFERENCES ======
const tempDisplay = document.getElementById('temperature-value');
const humDisplay = document.getElementById('humidity-value');
const moistDisplay = document.getElementById('moisture-value');
const thresholdInput = document.getElementById('moisture-threshold');
const thresholdButton = document.getElementById('set-threshold');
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
    // Fetch live data from your backend
    const response = await fetch('/api/data');
    if (!response.ok) {
      throw new Error(`HTTP error! Status: ${response.status}`);
    }

    // Parse JSON response
    const data = await response.json();

    // Expecting your backend to send:
    // { temperature: <num>, humidity: <num>, soil_moisture: <num> }

    // Update text values
    tempDisplay.textContent = `${data.temperature.toFixed(1)} °C`;
    humDisplay.textContent = `${data.humidity.toFixed(1)} %`;
    moistDisplay.textContent = `${data.soil_moisture.toFixed(1)} %`;

    // Update chart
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

// ====== THRESHOLD SENDER ======
thresholdButton.addEventListener('click', async () => {
  const thresholdValue = parseFloat(thresholdInput.value);

  if (isNaN(thresholdValue) || thresholdValue < 0 || thresholdValue > 100) {
    alert('Please enter a valid value between 0 and 100.');
    return;
  }

  try {
    const res = await fetch('/api/din', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ min_moisture: thresholdValue })
    });

    if (res.ok) {
      alert(`✅ Minimum soil moisture set to ${thresholdValue}%`);
    } else {
      alert('❌ Failed to send threshold to server.');
    }
  } catch (err) {
    console.error('Error sending threshold:', err);
    alert('⚠️ Network error sending threshold.');
  }
});

// ====== AUTO UPDATE ======
updateDashboard();
setInterval(updateDashboard, 3000);
