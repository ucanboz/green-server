// Function to fetch data from the backend API.
async function updateDashboard() {
    try {
        // Make a GET request to our API endpoint.
        const response = await fetch('/api/data');
        if (!response.ok) {
            throw new Error(`HTTP error! Status: ${response.status}`);
        }
        // Parse the JSON response.
        const data = await response.json();

        // Find the HTML elements by their ID.
        const tempElement = document.getElementById('temperature-value');
        const humidityElement = document.getElementById('humidity-value');

        // Update the content of the elements with the new data.
        // `toFixed(1)` formats the number to one decimal place.
        tempElement.textContent = data.temperature.toFixed(1);
        humidityElement.textContent = data.humidity.toFixed(1);

    } catch (error) {
        console.error("Could not fetch sensor data:", error);
    }
}

// Call the function once immediately on page load.
updateDashboard();

// Then, set an interval to call the function every 2000 milliseconds (2 seconds).
setInterval(updateDashboard, 2000);