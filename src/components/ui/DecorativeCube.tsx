import { useEffect, useRef, useState } from 'react';
import type { KeyboardEvent, PointerEvent } from 'react';

type Rotation = { x: number; y: number };
type DragStart = Rotation & { pointerId: number; clientX: number; clientY: number };

const CUBE_MOTION_STORAGE_KEY = 'gamepilot.ui.decorative-cube-motion';

export function DecorativeCube() {
  const [rotation, setRotation] = useState<Rotation>({ x: -24, y: -28 });
  const [isDragging, setIsDragging] = useState(false);
  const dragStart = useRef<DragStart | null>(null);

  useEffect(() => {
    try {
      document.documentElement.dataset.cubeMotion =
        window.localStorage.getItem(CUBE_MOTION_STORAGE_KEY) === 'off' ? 'off' : 'on';
    } catch {
      document.documentElement.dataset.cubeMotion = 'on';
    }
  }, []);

  const handlePointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0 && event.pointerType !== 'touch') return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    dragStart.current = {
      pointerId: event.pointerId,
      clientX: event.clientX,
      clientY: event.clientY,
      ...rotation,
    };
    setIsDragging(true);
  };

  const handlePointerMove = (event: PointerEvent<HTMLDivElement>) => {
    const start = dragStart.current;
    if (!start || start.pointerId !== event.pointerId) return;

    setRotation({
      x: start.x - (event.clientY - start.clientY) * 0.7,
      y: start.y + (event.clientX - start.clientX) * 0.7,
    });
  };

  const handlePointerEnd = (event: PointerEvent<HTMLDivElement>) => {
    if (dragStart.current?.pointerId !== event.pointerId) return;
    dragStart.current = null;
    setIsDragging(false);
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const step = 12;
    const next = { ...rotation };
    switch (event.key) {
      case 'ArrowLeft': next.y -= step; break;
      case 'ArrowRight': next.y += step; break;
      case 'ArrowUp': next.x -= step; break;
      case 'ArrowDown': next.x += step; break;
      default: return;
    }
    event.preventDefault();
    setRotation(next);
  };

  return (
    <div className="dashboard-cube-float hidden sm:grid place-items-center">
      <div
        className={`dashboard-cube-control${isDragging ? ' is-dragging' : ''}`}
        role="group"
        aria-label="Decorative 3D cube. Drag to rotate or use the arrow keys."
        tabIndex={0}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerEnd}
        onPointerCancel={handlePointerEnd}
        onKeyDown={handleKeyDown}
      >
        <div className="dashboard-cube-scene" style={{ transform: `rotateX(${rotation.x}deg) rotateY(${rotation.y}deg)` }}>
          <div className="dashboard-cube">
            <span className="dashboard-cube-face dashboard-cube-front" />
            <span className="dashboard-cube-face dashboard-cube-back" />
            <span className="dashboard-cube-face dashboard-cube-right" />
            <span className="dashboard-cube-face dashboard-cube-left" />
            <span className="dashboard-cube-face dashboard-cube-top" />
            <span className="dashboard-cube-face dashboard-cube-bottom" />
          </div>
        </div>
      </div>
    </div>
  );
}
