using System.Text.Json;
using LibreHardwareMonitor.Hardware;

var computer = new Computer { IsCpuEnabled = true };
try
{
    computer.Open();
    while (true)
    {
        try
        {
            var sensors = new List<(string Name, double Value)>();
            foreach (var hardware in computer.Hardware)
            {
                CollectCpuTemperatures(hardware, sensors);
            }

            var selected = sensors
                .OrderByDescending(sensor => IsPackageSensor(sensor.Name))
                .ThenByDescending(sensor => sensor.Value)
                .FirstOrDefault();

            if (sensors.Count == 0)
            {
                WriteReport("sensor_unavailable", null, null);
            }
            else
            {
                WriteReport("available", selected.Value, selected.Name);
            }
        }
        catch (UnauthorizedAccessException)
        {
            WriteReport("permission_denied", null, null);
        }
        catch
        {
            WriteReport("provider_error", null, null);
        }

        await Task.Delay(TimeSpan.FromSeconds(1));
    }
}
catch (UnauthorizedAccessException)
{
    WriteReport("permission_denied", null, null);
}
catch
{
    WriteReport("provider_error", null, null);
}
finally
{
    computer.Close();
}

static void CollectCpuTemperatures(IHardware hardware, List<(string Name, double Value)> readings)
{
    hardware.Update();
    if (hardware.HardwareType == HardwareType.Cpu)
    {
        foreach (var sensor in hardware.Sensors)
        {
            if (sensor.SensorType != SensorType.Temperature || sensor.Value is not float value)
                continue;

            var celsius = (double)value;
            if (double.IsFinite(celsius) && celsius is >= 0 and <= 130)
                readings.Add((sensor.Name, celsius));
        }
    }

    foreach (var child in hardware.SubHardware)
        CollectCpuTemperatures(child, readings);
}

static bool IsPackageSensor(string name) =>
    name.Contains("package", StringComparison.OrdinalIgnoreCase) ||
    name.Contains("tctl", StringComparison.OrdinalIgnoreCase) ||
    name.Contains("tdie", StringComparison.OrdinalIgnoreCase);

static void WriteReport(string status, double? temperatureC, string? sensorName)
{
    var report = new SensorReport(status, temperatureC, sensorName);
    Console.WriteLine(JsonSerializer.Serialize(report, new JsonSerializerOptions
    {
        PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower,
    }));
    Console.Out.Flush();
}

internal sealed record SensorReport(
    string Status,
    double? TemperatureC,
    string? SensorName);
