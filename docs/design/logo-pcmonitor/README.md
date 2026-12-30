# Logo de PCMonitor: diseño aprobado

Logo "Mamparo modular", aprobado el 2026-12-30. Es para el ícono del `.exe`, del acceso directo y de la barra de tareas.

| Archivo | Para qué |
|---|---|
| `opcion.svg` | Versión principal, de 32 px para arriba |
| `opcion-16.svg` | Versión de 16 px, con menos formas |

## Brief

Medio: imagen. El pedido fue un logo que se lea a 16x16 y siga `docs/design/DESIGN.md`: cian y ámbar sobre fondo oscuro, un solo punto encendido, formas rectas y colores planos. Tiene que verse en barras de tareas claras y oscuras, y no lleva letras.

## Por qué ganó

Se compararon tres direcciones: esta, un ventilador y el historial en escalones. El usuario eligió esta y pidió más zona oscura. Era la más nítida a 16 px y la única sin una lectura equivocada: las aspas del ventilador recordaban a una esvástica y la placa del historial, a una carpeta de Windows.

## Decisiones

- **Idea:** el Tablero en miniatura. Un marco, una viga en escuadra que encierra un panel frío chico y una zona oscura en L donde brilla una sola Lectura.
- **Grilla:** 16x16 unidades; en `opcion.svg`, cada una mide 16. Marco de 1, viga de 2. Todo cae en unidades enteras.
- **Silueta:** cuadrado con las esquinas en escalón de 1 unidad, por fuera y por dentro. Sin el escalón interior, el marco se cortaba en las esquinas.
- **Zona oscura:** a 16 px, el cian del marco y la viga bajó de 54,8 % a 34,1 % del ícono, para acercarlo al Tablero.
- **La luz:** 5x6 unidades de amarillo sobre 5x4 de naranja, con 2 libres arriba y 2 abajo. El corte coincide con el borde de abajo de la viga.
- **A 16 px** se van las ranuras, el tono propio de la viga y el segundo cian.
- **Variantes descartadas:** dos paneles hondos parecían un gráfico de barras; tres zonas cerradas, un ícono de dashboard; una viga de 1 unidad perdía peso.

| Token | Color | Uso |
|---|---|---|
| `--cian-viga` | `#20878a` | Marco. Contraste de 3,87 sobre `#f3f3f3` y 3,97 sobre `#1c1c1c` |
| `--cian-marco` | `#197679` | Viga y ranuras, solo en la versión grande |
| `--grafito` | `#080c0e` | Fondo de los paneles |
| `--cian-vivo` | `#1bdcdf` | Lectura fría |
| `--cian-foco` | `#269ea1` | Base de la Lectura fría, solo en la versión grande |
| `--fosforo-vivo` | `#f0b445` | La luz: el único punto encendido |
| `--ambar-calor` | `#d9822b` | Base de la luz |

## Límites

- A 20 y 24 px (escala de 125 % y 150 %) la grilla no cae en píxeles enteros y el marco sale desparejo. El `.ico` necesita un dibujo propio para esos tamaños.
- Se probó dibujado en un navegador. Falta verlo como `.ico` en la barra de tareas, el menú Inicio y el escritorio.
