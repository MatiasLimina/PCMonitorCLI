# Reglas de diseño

Valen para toda la interfaz de PCMonitorCLI. El diseño aprobado está en `docs/design/tablero-nave/`.

## Color

- **La interfaz combina cian y ámbar sobre fondo oscuro, con los valores de `docs/design/tablero-nave/tokens.css`. El cian es para la estructura y los datos fríos; el ámbar, para Temperatura, Carga y Consumo. Nunca una paleta de un solo color.**
  Por qué: es la paleta que más le gustó al usuario; la eligió sobre una monocromática ámbar.
  <!-- 2026-12-27: "quiero los colores de la opción C"; "me gusto mas" -->

## Espaciado y layout

- **Toda pantalla abre solo con los datos principales de cada Componente: temperatura, ventilador y uso, o sus equivalentes si no los tiene. Los demás Sensores van en una lista cerrada, que muestra cuántos hay y con qué tecla se abre. Única excepción: el explorador, que existe para mostrar todos.**
  Por qué: para no sobrecargar.
  <!-- 2026-12-27: "que vengan default ciertos datos q me importan, temp ventilador usage y que los demas sensores se abran de una lista desplegabe para no sobrecargar" -->

- **El historial de una Lectura se dibuja de izquierda a derecha, con "ahora" a la derecha. Nunca en vertical.**
  Por qué: el gráfico vertical no se entendía ni gustaba.
  <!-- 2026-12-27: "No me gusta el gráfico de la temperatura, mostrame otras opc"; "ni se entendia ni me gustaba" -->

## Movimiento

- **En la vista en grande, cada dato principal lleva su cifra y un dibujo que se mueve con la Lectura: ventilador que gira para las RPM, gráfico para el uso. Nunca solo texto. Los dibujos usan los mismos caracteres y colores que el resto. Única excepción: por debajo de 80x24, si no hay lugar, se van los dibujos y al final la cifra pasa a texto.**
  Por qué: el dibujo es lo que hace que parezca un tablero de nave y no una tabla.
  <!-- 2026-12-27: "Un ventilador que gira y los rpsm + otro panel cn el usage y algun grafico que siga la tematica" -->
