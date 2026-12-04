import { useEffect, useRef } from "react";

const COLUMNS = 18;
const ROWS = 10;
const SQRT_3 = Math.sqrt(3);

export function HexMap() {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    const context = canvas?.getContext("2d");
    if (!canvas || !context) return;

    const draw = () => {
      const bounds = canvas.getBoundingClientRect();
      if (bounds.width === 0 || bounds.height === 0) return;

      const pixelRatio = Math.min(window.devicePixelRatio || 1, 2);
      canvas.width = Math.round(bounds.width * pixelRatio);
      canvas.height = Math.round(bounds.height * pixelRatio);
      context.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
      context.clearRect(0, 0, bounds.width, bounds.height);

      const radius = Math.min(
        bounds.width / (2 + 1.5 * (COLUMNS - 1) + 0.5),
        bounds.height / (SQRT_3 * (ROWS + 0.5)),
      ) * 0.88;
      const gridWidth = 2 * radius + 1.5 * radius * (COLUMNS - 1);
      const gridHeight = SQRT_3 * radius * (ROWS + 0.5);
      const offsetX = (bounds.width - gridWidth) / 2 + radius;
      const offsetY = (bounds.height - gridHeight) / 2 + (SQRT_3 * radius) / 2;

      for (let column = 0; column < COLUMNS; column += 1) {
        for (let row = 0; row < ROWS; row += 1) {
          const centerX = offsetX + column * 1.5 * radius;
          const centerY = offsetY + row * SQRT_3 * radius + (column % 2) * SQRT_3 * radius / 2;
          context.beginPath();
          for (let point = 0; point < 6; point += 1) {
            const angle = (Math.PI / 180) * (60 * point);
            const x = centerX + radius * Math.cos(angle);
            const y = centerY + radius * Math.sin(angle);
            if (point === 0) context.moveTo(x, y);
            else context.lineTo(x, y);
          }
          context.closePath();
          context.fillStyle = (column + row) % 4 === 0 ? "#d4dfd1" : "#e0e8dc";
          context.fill();
          context.strokeStyle = "#b8c7b8";
          context.lineWidth = 1;
          context.stroke();
        }
      }
    };

    const observer = new ResizeObserver(draw);
    observer.observe(canvas);
    draw();
    return () => observer.disconnect();
  }, []);

  return (
    <canvas
      ref={canvasRef}
      className="hex-canvas"
      role="img"
      aria-label="Procedural neutral hex grid. No campaign map data is loaded."
    />
  );
}
