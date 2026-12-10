//! PROTOTIPO DESCARTABLE — Fuente de sensores falsa basada en la PC de referencia (#5).
//! Simula el árbol real (Gigabyte B550M AORUS ELITE + IT8688E, Ryzen 7 3700X, GTX 1660 SUPER,
//! 2x DIMM Corsair, SSD/HDD, Red), Sensores estáticos, Sensores sin Lectura y la Limitación `sin_admin`.

use crate::model::{Componente, Instantanea, Limitacion, Sensor, TipoSensor};

struct SpecSensor {
    id: &'static str,
    nombre: &'static str,
    tipo: TipoSensor,
    base: Option<f64>,
    jitter: f64,
    min_clamp: f64,
    max_clamp: f64,
    requiere_admin: bool,
    actual: Option<f64>,
}

impl SpecSensor {
    fn dinamico(
        id: &'static str,
        nombre: &'static str,
        tipo: TipoSensor,
        base: f64,
        jitter: f64,
        min_clamp: f64,
        max_clamp: f64,
        requiere_admin: bool,
    ) -> Self {
        Self {
            id,
            nombre,
            tipo,
            base: Some(base),
            jitter,
            min_clamp,
            max_clamp,
            requiere_admin,
            actual: Some(base),
        }
    }

    fn estatico(
        id: &'static str,
        nombre: &'static str,
        tipo: TipoSensor,
        valor: f64,
        requiere_admin: bool,
    ) -> Self {
        Self {
            id,
            nombre,
            tipo,
            base: Some(valor),
            jitter: 0.0,
            min_clamp: valor,
            max_clamp: valor,
            requiere_admin,
            actual: Some(valor),
        }
    }

    fn sin_lectura(
        id: &'static str,
        nombre: &'static str,
        tipo: TipoSensor,
        requiere_admin: bool,
    ) -> Self {
        Self {
            id,
            nombre,
            tipo,
            base: None,
            jitter: 0.0,
            min_clamp: 0.0,
            max_clamp: 0.0,
            requiere_admin,
            actual: None,
        }
    }
}

struct SpecComponente {
    id: &'static str,
    nombre: &'static str,
    requiere_admin: bool,
    subcomponentes: Vec<SpecComponente>,
    sensores: Vec<SpecSensor>,
}

pub struct FuenteFalsa {
    rng: u64,
    tick: u64,
    componentes: Vec<SpecComponente>,
}

impl FuenteFalsa {
    pub fn nueva() -> Self {
        Self {
            rng: 0x5EED_CAFE_1234_5678,
            tick: 0,
            componentes: arbol_pc_referencia(),
        }
    }

    fn next_unit(&mut self) -> f64 {
        // xorshift64 -> [-1.0, 1.0]
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        let norm = (x as f64) / (u64::MAX as f64);
        norm * 2.0 - 1.0
    }

    pub fn pedir_instantanea(&mut self, sin_admin: bool) -> Instantanea {
        self.tick += 1;
        // Simula ráfagas periódicas de carga (p. ej. al compilar o abrir algo)
        let carga_extra = if (self.tick / 8) % 3 == 1 { 1.0 } else { 0.0 };

        let mut comps = Vec::new();
        let mut specs = std::mem::take(&mut self.componentes);
        for spec in &mut specs {
            if let Some(c) = self.emitir_componente(spec, sin_admin, carga_extra) {
                comps.push(c);
            }
        }
        self.componentes = specs;

        let limitaciones = if sin_admin {
            vec![Limitacion {
                codigo: "sin_admin".to_string(),
                mensaje: "Faltan Sensores (placa madre, temperaturas/consumo de CPU y SPD de RAM): abrí la app como administrador para ver todos los datos.".to_string(),
            }]
        } else {
            Vec::new()
        };

        Instantanea {
            componentes: comps,
            limitaciones,
        }
    }

    fn emitir_componente(
        &mut self,
        spec: &mut SpecComponente,
        sin_admin: bool,
        carga_extra: f64,
    ) -> Option<Componente> {
        if sin_admin && spec.requiere_admin {
            return None;
        }

        let mut sensores = Vec::new();
        for s in &mut spec.sensores {
            if sin_admin && s.requiere_admin {
                continue;
            }
            if let (Some(base), Some(cur)) = (s.base, s.actual) {
                if s.jitter > 0.0 {
                    let drift = (base + carga_extra * s.jitter * 1.4 - cur) * 0.25;
                    let noise = self.next_unit() * s.jitter;
                    let next = (cur + drift + noise).clamp(s.min_clamp, s.max_clamp);
                    s.actual = Some(next);
                }
            }
            sensores.push(Sensor {
                id: s.id.to_string(),
                nombre: s.nombre.to_string(),
                tipo: s.tipo,
                lectura: s.actual,
            });
        }

        let mut subcomponentes = Vec::new();
        for sub in &mut spec.subcomponentes {
            if let Some(c) = self.emitir_componente(sub, sin_admin, carga_extra) {
                subcomponentes.push(c);
            }
        }

        if sensores.is_empty() && subcomponentes.is_empty() {
            return None;
        }

        Some(Componente {
            id: spec.id.to_string(),
            nombre: spec.nombre.to_string(),
            subcomponentes,
            sensores,
        })
    }
}

fn arbol_pc_referencia() -> Vec<SpecComponente> {
    use TipoSensor::*;

    vec![
        SpecComponente {
            id: "/mainboard",
            nombre: "Gigabyte B550M AORUS ELITE",
            requiere_admin: false,
            sensores: vec![],
            subcomponentes: vec![SpecComponente {
                id: "/lpc/it8688e",
                nombre: "ITE IT8688E (Super I/O)",
                requiere_admin: true,
                subcomponentes: vec![],
                sensores: vec![
                    SpecSensor::dinamico("/lpc/v/0", "Vcore", Voltaje, 1.272, 0.018, 0.9, 1.45, true),
                    SpecSensor::dinamico("/lpc/v/1", "+3.3V", Voltaje, 3.312, 0.008, 3.2, 3.4, true),
                    SpecSensor::dinamico("/lpc/v/2", "+5V", Voltaje, 5.040, 0.010, 4.9, 5.15, true),
                    SpecSensor::dinamico("/lpc/v/3", "+12V", Voltaje, 12.096, 0.024, 11.8, 12.3, true),
                    SpecSensor::dinamico("/lpc/v/4", "VSoC", Voltaje, 1.092, 0.006, 0.95, 1.2, true),
                    SpecSensor::dinamico("/lpc/t/0", "System", Temperatura, 36.0, 0.6, 28.0, 55.0, true),
                    SpecSensor::dinamico("/lpc/t/1", "VSoC MOS", Temperatura, 44.0, 1.0, 34.0, 75.0, true),
                    SpecSensor::dinamico("/lpc/t/2", "CPU", Temperatura, 47.0, 2.0, 35.0, 82.0, true),
                    SpecSensor::dinamico("/lpc/t/3", "VRM MOS", Temperatura, 48.0, 1.2, 36.0, 85.0, true),
                    SpecSensor::dinamico("/lpc/t/4", "Chipset", Temperatura, 42.0, 0.5, 35.0, 68.0, true),
                    SpecSensor::dinamico("/lpc/f/0", "CPU Fan", Ventilador, 1220.0, 45.0, 600.0, 2200.0, true),
                    SpecSensor::dinamico("/lpc/f/1", "System Fan #1", Ventilador, 910.0, 25.0, 500.0, 1600.0, true),
                    SpecSensor::dinamico("/lpc/f/2", "System Fan #2", Ventilador, 875.0, 20.0, 500.0, 1500.0, true),
                    SpecSensor::sin_lectura("/lpc/c/0", "CPU Fan", ControlVentilador, true),
                    SpecSensor::sin_lectura("/lpc/c/1", "System Fan #1", ControlVentilador, true),
                    SpecSensor::dinamico("/lpc/c/2", "System Fan #2", ControlVentilador, 46.0, 1.5, 25.0, 100.0, true),
                ],
            }],
        },
        SpecComponente {
            id: "/amdcpu/0",
            nombre: "AMD Ryzen 7 3700X",
            requiere_admin: false,
            subcomponentes: vec![],
            sensores: vec![
                SpecSensor::dinamico("/cpu/t/0", "Core (Tctl/Tdie)", Temperatura, 53.5, 3.2, 38.0, 88.0, true),
                SpecSensor::dinamico("/cpu/t/1", "CCD1 (Tdie)", Temperatura, 51.0, 2.8, 36.0, 86.0, true),
                SpecSensor::dinamico("/cpu/t/2", "SoC", Temperatura, 43.2, 0.8, 34.0, 65.0, true),
                SpecSensor::dinamico("/cpu/p/0", "Package", Consumo, 46.5, 7.5, 22.0, 88.0, true),
                SpecSensor::dinamico("/cpu/p/1", "Cores", Consumo, 28.0, 6.0, 8.0, 68.0, true),
                SpecSensor::dinamico("/cpu/p/2", "Core #1", Consumo, 4.2, 1.4, 0.5, 14.0, true),
                SpecSensor::dinamico("/cpu/p/3", "Core #2", Consumo, 3.8, 1.3, 0.5, 14.0, true),
                SpecSensor::dinamico("/cpu/p/4", "Core #3", Consumo, 3.1, 1.1, 0.4, 12.0, true),
                SpecSensor::dinamico("/cpu/p/5", "Core #4", Consumo, 2.9, 1.0, 0.4, 12.0, true),
                SpecSensor::dinamico("/cpu/v/0", "Core (SVI2 TFN)", Voltaje, 1.285, 0.045, 0.90, 1.47, true),
                SpecSensor::dinamico("/cpu/v/1", "SoC (SVI2 TFN)", Voltaje, 1.088, 0.008, 0.98, 1.18, true),
                SpecSensor::dinamico("/cpu/v/2", "Core #1 VID", Voltaje, 1.325, 0.040, 0.95, 1.48, true),
                SpecSensor::dinamico("/cpu/v/3", "Core #2 VID", Voltaje, 1.300, 0.040, 0.95, 1.48, true),
                SpecSensor::dinamico("/cpu/i/0", "TDC", Corriente, 24.5, 4.5, 8.0, 60.0, true),
                SpecSensor::dinamico("/cpu/i/1", "EDC", Corriente, 41.0, 8.0, 15.0, 90.0, true),
                SpecSensor::dinamico("/cpu/clk/bus", "Bus Speed", Reloj, 100.0, 0.2, 99.5, 100.5, false),
                SpecSensor::dinamico("/cpu/clk/1", "Core #1", Reloj, 4225.0, 180.0, 3600.0, 4400.0, false),
                SpecSensor::dinamico("/cpu/clk/2", "Core #2", Reloj, 4150.0, 170.0, 3600.0, 4400.0, false),
                SpecSensor::dinamico("/cpu/clk/3", "Core #3", Reloj, 3980.0, 160.0, 3600.0, 4400.0, false),
                SpecSensor::dinamico("/cpu/clk/4", "Core #4", Reloj, 3920.0, 150.0, 3600.0, 4350.0, false),
                SpecSensor::dinamico("/cpu/clk/5", "Core #5", Reloj, 3850.0, 140.0, 3600.0, 4300.0, false),
                SpecSensor::dinamico("/cpu/clk/6", "Core #6", Reloj, 3820.0, 130.0, 3600.0, 4300.0, false),
                SpecSensor::dinamico("/cpu/clk/7", "Core #7", Reloj, 3780.0, 120.0, 3600.0, 4250.0, false),
                SpecSensor::dinamico("/cpu/clk/8", "Core #8", Reloj, 3760.0, 110.0, 3600.0, 4250.0, false),
                SpecSensor::dinamico("/cpu/load/0", "CPU Total", Carga, 21.5, 8.5, 2.0, 100.0, false),
                SpecSensor::dinamico("/cpu/load/1", "Core #1 Thread #1", Carga, 34.0, 14.0, 1.0, 100.0, false),
                SpecSensor::dinamico("/cpu/load/2", "Core #1 Thread #2", Carga, 18.0, 10.0, 0.0, 100.0, false),
                SpecSensor::dinamico("/cpu/load/3", "Core #2 Thread #1", Carga, 29.0, 12.0, 1.0, 100.0, false),
                SpecSensor::dinamico("/cpu/load/4", "Core #2 Thread #2", Carga, 14.0, 9.0, 0.0, 100.0, false),
                SpecSensor::dinamico("/cpu/load/5", "Core #3 Thread #1", Carga, 22.0, 11.0, 0.0, 100.0, false),
                SpecSensor::dinamico("/cpu/load/6", "Core #3 Thread #2", Carga, 11.0, 8.0, 0.0, 100.0, false),
                SpecSensor::dinamico("/cpu/load/7", "Core #4 Thread #1", Carga, 19.0, 10.0, 0.0, 100.0, false),
                SpecSensor::dinamico("/cpu/load/8", "Core #4 Thread #2", Carga, 9.0, 7.0, 0.0, 100.0, false),
            ],
        },
        SpecComponente {
            id: "/gpu-nvidia/0",
            nombre: "NVIDIA GeForce GTX 1660 SUPER",
            requiere_admin: false,
            subcomponentes: vec![],
            sensores: vec![
                SpecSensor::dinamico("/gpu/t/0", "GPU Core", Temperatura, 44.0, 1.8, 32.0, 82.0, false),
                SpecSensor::dinamico("/gpu/t/1", "GPU Hot Spot", Temperatura, 56.5, 2.2, 42.0, 94.0, false),
                SpecSensor::dinamico("/gpu/p/0", "GPU Package", Consumo, 24.5, 6.5, 11.0, 125.0, false),
                SpecSensor::dinamico("/gpu/v/0", "GPU Core", Voltaje, 0.725, 0.050, 0.62, 1.05, false),
                SpecSensor::dinamico("/gpu/clk/0", "GPU Core", Reloj, 1530.0, 120.0, 300.0, 1965.0, false),
                SpecSensor::dinamico("/gpu/clk/1", "GPU Memory", Reloj, 7000.0, 40.0, 810.0, 7001.0, false),
                SpecSensor::dinamico("/gpu/load/0", "GPU Core", Carga, 14.0, 7.0, 0.0, 100.0, false),
                SpecSensor::dinamico("/gpu/load/1", "GPU Memory Controller", Carga, 9.0, 4.0, 0.0, 100.0, false),
                SpecSensor::dinamico("/gpu/load/2", "GPU Video Engine", Carga, 4.0, 3.0, 0.0, 100.0, false),
                SpecSensor::dinamico("/gpu/load/3#mem", "GPU Memory", Carga, 28.5, 1.2, 10.0, 100.0, false),
                SpecSensor::dinamico("/gpu/load/3#bus", "GPU Bus", Carga, 3.0, 2.0, 0.0, 100.0, false),
                SpecSensor::dinamico("/gpu/f/0", "GPU Fan", Ventilador, 1050.0, 40.0, 0.0, 2600.0, false),
                SpecSensor::dinamico("/gpu/c/0", "GPU Fan", ControlVentilador, 38.0, 2.0, 0.0, 100.0, false),
                SpecSensor::dinamico("/gpu/d/0", "GPU Memory Used", Datos, 1.7, 0.08, 0.5, 6.0, false),
                SpecSensor::dinamico("/gpu/d/1", "GPU Memory Free", Datos, 4.3, 0.08, 0.0, 5.5, false),
                SpecSensor::estatico("/gpu/d/2", "GPU Memory Total", Datos, 6.0, false),
            ],
        },
        SpecComponente {
            id: "/ram",
            nombre: "Memoria RAM",
            requiere_admin: false,
            sensores: vec![
                SpecSensor::dinamico("/ram/load/0", "Memory", Carga, 54.2, 0.8, 20.0, 95.0, false),
                SpecSensor::dinamico("/ram/d/0", "Memory Used", Datos, 8.7, 0.12, 3.0, 15.5, false),
                SpecSensor::dinamico("/ram/d/1", "Memory Available", Datos, 7.3, 0.12, 0.5, 13.0, false),
            ],
            subcomponentes: vec![
                SpecComponente {
                    id: "/ram/spd/0",
                    nombre: "Corsair Vengeance LPX 8GB #1 (SPD)",
                    requiere_admin: true,
                    subcomponentes: vec![],
                    sensores: vec![
                        SpecSensor::dinamico("/ram/spd/0/t", "DIMM #1", Temperatura, 34.5, 0.4, 28.0, 50.0, true),
                        SpecSensor::estatico("/ram/spd/0/cap", "Capacidad", Datos, 8.0, true),
                        SpecSensor::estatico("/ram/spd/0/tcl", "CAS Latency (tCL)", Timing, 16.0, true),
                        SpecSensor::estatico("/ram/spd/0/trcd", "tRCD", Timing, 18.0, true),
                    ],
                },
                SpecComponente {
                    id: "/ram/spd/1",
                    nombre: "Corsair Vengeance LPX 8GB #2 (SPD)",
                    requiere_admin: true,
                    subcomponentes: vec![],
                    sensores: vec![
                        SpecSensor::dinamico("/ram/spd/1/t", "DIMM #2", Temperatura, 35.0, 0.4, 28.0, 50.0, true),
                        SpecSensor::estatico("/ram/spd/1/cap", "Capacidad", Datos, 8.0, true),
                        SpecSensor::estatico("/ram/spd/1/tcl", "CAS Latency (tCL)", Timing, 16.0, true),
                    ],
                },
            ],
        },
        SpecComponente {
            id: "/sata/0",
            nombre: "Gigabyte GP-GSTFS31240GNTD (SSD)",
            requiere_admin: false,
            subcomponentes: vec![],
            sensores: vec![
                SpecSensor::dinamico("/sata/0/t", "Temperature", Temperatura, 35.0, 0.5, 25.0, 60.0, false),
                SpecSensor::estatico("/sata/0/used", "Used Space", Carga, 71.4, false),
                SpecSensor::dinamico("/sata/0/act", "Total Activity", Carga, 4.5, 5.0, 0.0, 100.0, false),
                SpecSensor::estatico("/sata/0/life", "Remaining Life", Nivel, 96.0, false),
                SpecSensor::estatico("/sata/0/hrs", "Power-On Hours", Tiempo, 8420.0, false),
                SpecSensor::dinamico("/sata/0/r", "Read Rate", Throughput, 12.4, 10.0, 0.0, 480.0, false),
                SpecSensor::dinamico("/sata/0/w", "Write Rate", Throughput, 6.2, 6.0, 0.0, 420.0, false),
            ],
        },
        SpecComponente {
            id: "/sata/1",
            nombre: "Seagate ST2000DM008 (HDD)",
            requiere_admin: false,
            subcomponentes: vec![],
            sensores: vec![
                SpecSensor::dinamico("/sata/1/t", "Temperature", Temperatura, 33.0, 0.3, 24.0, 52.0, false),
                SpecSensor::estatico("/sata/1/used", "Used Space", Carga, 62.8, false),
                SpecSensor::dinamico("/sata/1/act", "Total Activity", Carga, 1.5, 2.5, 0.0, 100.0, false),
                SpecSensor::estatico("/sata/1/hrs", "Power-On Hours", Tiempo, 11240.0, false),
                SpecSensor::dinamico("/sata/1/r", "Read Rate", Throughput, 3.1, 4.0, 0.0, 190.0, false),
                SpecSensor::dinamico("/sata/1/w", "Write Rate", Throughput, 1.4, 2.0, 0.0, 175.0, false),
            ],
        },
        SpecComponente {
            id: "/nic/0",
            nombre: "Realtek PCIe GbE Family Controller",
            requiere_admin: false,
            subcomponentes: vec![],
            sensores: vec![
                SpecSensor::dinamico("/nic/0/load", "Network Utilization", Carga, 2.4, 2.0, 0.0, 100.0, false),
                SpecSensor::dinamico("/nic/0/dl", "Download Speed", Throughput, 4.8, 3.5, 0.0, 110.0, false),
                SpecSensor::dinamico("/nic/0/ul", "Upload Speed", Throughput, 0.6, 0.5, 0.0, 40.0, false),
                SpecSensor::dinamico("/nic/0/dl_tot", "Data Downloaded", Datos, 18.4, 0.02, 18.4, 999.0, false),
                SpecSensor::estatico("/nic/0/otro", "Link Status Code", Otro, 1.0, false),
            ],
        },
    ]
}
