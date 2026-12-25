using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Text;
using System.Web.Script.Serialization;
using LibreHardwareMonitor.Hardware;

/// Vuelca LibreHardwareMonitorLib casi crudo. Por cada línea que llega por stdin
/// actualiza todo y responde una línea de JSON; termina cuando stdin se cierra.
/// La traducción al dominio de la app se hace en Rust: `src/fuente_lhm.rs`.
static class Program
{
    static int Main()
    {
        using var salida = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false));
        // stdout es solo para respuestas, aunque una librería quiera escribir algo.
        Console.SetOut(TextWriter.Null);
        try
        {
            Atender(salida);
            return 0;
        }
        catch (Exception error)
        {
            Responder(salida, new { error = error.Message });
            return 1;
        }
    }

    // Aparte de Main, para que ahí se pueda informar si falta una DLL de LHM.
    [MethodImpl(MethodImplOptions.NoInlining)]
    static void Atender(TextWriter salida)
    {
        var computer = new Computer
        {
            IsBatteryEnabled = true,
            IsControllerEnabled = true,
            IsCpuEnabled = true,
            IsGpuEnabled = true,
            IsMemoryEnabled = true,
            IsMotherboardEnabled = true,
            IsNetworkEnabled = true,
            IsPowerMonitorEnabled = true,
            IsPsuEnabled = true,
            IsStorageEnabled = true,
        };
        computer.Open();
        while (Console.In.ReadLine() != null)
        {
            Responder(salida, new { componentes = computer.Hardware.Select(Volcar).ToList() });
        }
        computer.Close();
    }

    static object Volcar(IHardware hardware)
    {
        hardware.Update();
        return new
        {
            identificador = hardware.Identifier.ToString(),
            nombre = hardware.Name,
            sensores = hardware.Sensors.Select(Volcar).ToList(),
            subcomponentes = hardware.SubHardware.Select(Volcar).ToList(),
        };
    }

    static object Volcar(ISensor sensor)
    {
        // LHM guarda un día de historial por Sensor, y acá no se usa.
        sensor.ValuesTimeWindow = TimeSpan.Zero;
        return new
        {
            identificador = sensor.Identifier.ToString(),
            nombre = sensor.Name,
            tipo = sensor.SensorType.ToString(),
            valor = EnJson(sensor.Value),
        };
    }

    /// JSON no tiene NaN ni infinitos.
    static float? EnJson(float? valor) =>
        valor is float v && !float.IsNaN(v) && !float.IsInfinity(v) ? v : null;

    static void Responder(TextWriter salida, object respuesta)
    {
        var serializador = new JavaScriptSerializer { MaxJsonLength = int.MaxValue };
        salida.WriteLine(serializador.Serialize(respuesta));
        salida.Flush();
    }
}
