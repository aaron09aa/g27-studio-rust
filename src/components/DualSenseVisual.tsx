import React from "react";
import dualsenseImg from "../assets/dualsense.jpg";
import { TARGET_MAP } from "../types";

interface Props {
  activeTargets: Set<string>;
  wheel: number;
  leftY: number;
  rightX: number;
  rightY: number;
  rumble: [number, number];
  rumbleHistory: number[];
  buttonToTarget: Record<string, string>;
  connected: boolean;
  captureTarget: string | null;
  onSelectTarget: (targetId: string) => void;
  onCancelCapture: () => void;
  onOpenMappings: (targetId: string) => void;
}

interface Hotspot {
  target: string;
  label: string;
  left: number; // %
  top: number; // %
  w: number; // %
  h: number; // %
  shape?: "circle" | "pill" | "rect";
}

const HOTSPOTS: Hotspot[] = [
  // Gatillos L2 / R2 (sobre los hombros del DualSense)
  { target: "TRIGGER_L2", label: "L2", left: 27.5, top: 13.5, w: 11, h: 6.5, shape: "pill" },
  { target: "TRIGGER_R2", label: "R2", left: 72.5, top: 13.5, w: 11, h: 6.5, shape: "pill" },
  // Bumpers L1 / R1
  { target: "XUSB_GAMEPAD_LEFT_SHOULDER", label: "L1", left: 27.5, top: 21.8, w: 11, h: 5.8, shape: "pill" },
  { target: "XUSB_GAMEPAD_RIGHT_SHOULDER", label: "R1", left: 72.5, top: 21.8, w: 11, h: 5.8, shape: "pill" },
  // Create / Options
  { target: "XUSB_GAMEPAD_BACK", label: "Share", left: 33.1, top: 28.0, w: 4.6, h: 7.5, shape: "pill" },
  { target: "XUSB_GAMEPAD_START", label: "Opt", left: 66.9, top: 28.0, w: 4.6, h: 7.5, shape: "pill" },
  // Touchpad central
  { target: "TOUCHPAD", label: "PANEL (T)", left: 50.0, top: 32.0, w: 26.5, h: 19.5, shape: "rect" },
  // D-Pad
  { target: "XUSB_GAMEPAD_DPAD_UP", label: "↑", left: 27.4, top: 33.0, w: 5.0, h: 6.5, shape: "rect" },
  { target: "XUSB_GAMEPAD_DPAD_DOWN", label: "↓", left: 27.4, top: 44.0, w: 5.0, h: 6.5, shape: "rect" },
  { target: "XUSB_GAMEPAD_DPAD_LEFT", label: "←", left: 23.4, top: 38.5, w: 5.0, h: 6.5, shape: "rect" },
  { target: "XUSB_GAMEPAD_DPAD_RIGHT", label: "→", left: 31.3, top: 38.5, w: 5.0, h: 6.5, shape: "rect" },
  // Botones frontales PlayStation
  { target: "XUSB_GAMEPAD_Y", label: "△", left: 72.5, top: 31.5, w: 6.4, h: 8.5, shape: "circle" },
  { target: "XUSB_GAMEPAD_B", label: "○", left: 77.7, top: 38.6, w: 6.4, h: 8.5, shape: "circle" },
  { target: "XUSB_GAMEPAD_A", label: "×", left: 72.5, top: 45.6, w: 6.4, h: 8.5, shape: "circle" },
  { target: "XUSB_GAMEPAD_X", label: "□", left: 67.3, top: 38.6, w: 6.4, h: 8.5, shape: "circle" },
  // Botón PS central
  { target: "XUSB_GAMEPAD_GUIDE", label: "PS", left: 50.0, top: 51.0, w: 6.5, h: 8.5, shape: "circle" },
  // Flechas del joystick derecho (alrededor de R3)
  { target: "RS_UP", label: "R↑", left: 61.8, top: 42.5, w: 4.8, h: 5.6, shape: "pill" },
  { target: "RS_DOWN", label: "R↓", left: 61.8, top: 61.2, w: 4.8, h: 5.6, shape: "pill" },
  { target: "RS_LEFT", label: "R←", left: 54.8, top: 51.8, w: 4.8, h: 5.6, shape: "pill" },
  { target: "RS_RIGHT", label: "R→", left: 68.8, top: 51.8, w: 4.8, h: 5.6, shape: "pill" },
];

export const DualSenseVisual: React.FC<Props> = ({
  activeTargets,
  wheel,
  leftY,
  rightX,
  rightY,
  rumble,
  rumbleHistory,
  buttonToTarget,
  connected,
  captureTarget,
  onSelectTarget,
  onCancelCapture,
  onOpenMappings,
}) => {
  const [large, small] = rumble;
  const rumbleNorm = Math.max(large, small) / 255;

  // Inverso: target -> lista de botones físicos asignados
  const assignedByTarget: Record<string, string[]> = {};
  for (const [btn, target] of Object.entries(buttonToTarget)) {
    if (!assignedByTarget[target]) assignedByTarget[target] = [];
    assignedByTarget[target].push(`B${btn}`);
  }

  const lxOffset = Math.max(-1, Math.min(1, wheel / 32767)) * 7;
  const lyOffset = -Math.max(-1, Math.min(1, leftY / 32768)) * 7;
  const rxOffset = Math.max(-1, Math.min(1, rightX / 32768)) * 7;
  const ryOffset = -Math.max(-1, Math.min(1, rightY / 32768)) * 7;

  const tooltipFor = (target: string) => {
    const def = TARGET_MAP[target];
    const assigned = assignedByTarget[target]?.join(", ") || "Sin botón";
    return `${def ? def.label : target} — Asignado: ${assigned} (clic para configurar)`;
  };

  return (
    <div className="visual-panel">
      <div className="visual-header">
        <span className="section-kicker">MANDO VIRTUAL · DUALSENSE / XBOX</span>
        <span className="hint-inline">
          {connected
            ? "Clic en un botón para asignarlo al instante"
            : "Pulsa un botón para ir a Asignaciones"}
        </span>
      </div>

      {captureTarget && (
        <div className="capture-banner">
          <div className="capture-banner-text">
            <span className="capture-dot" />
            <span>
              Pulsa el botón del G27 para asignar{" "}
              <strong>{TARGET_MAP[captureTarget]?.label ?? captureTarget}</strong>
            </span>
          </div>
          <div className="capture-banner-actions">
            <button
              type="button"
              className="btn-mini"
              onClick={() => onOpenMappings(captureTarget)}
            >
              Manual
            </button>
            <button
              type="button"
              className="btn-mini btn-mini-danger"
              onClick={onCancelCapture}
            >
              Cancelar
            </button>
          </div>
        </div>
      )}

      <div className={`controller-stage ${rumbleNorm > 0.05 ? "rumbling-pad" : ""}`}>
        <div className="controller-frame">
          <img
            src={dualsenseImg}
            alt="DualSense Controller"
            className="controller-photo"
            draggable={false}
          />

          {/* Hotspots interactivos */}
          {HOTSPOTS.map((h) => {
            const active = activeTargets.has(h.target);
            const hasMap = Boolean(assignedByTarget[h.target]?.length);
            const isCapturing = captureTarget === h.target;
            return (
              <button
                key={h.target}
                type="button"
                className={`pad-hotspot shape-${h.shape ?? "rect"} ${active ? "active" : ""} ${hasMap ? "mapped" : ""} ${isCapturing ? "capturing" : ""}`}
                style={{
                  left: `${h.left}%`,
                  top: `${h.top}%`,
                  width: `${h.w}%`,
                  height: `${h.h}%`,
                }}
                title={tooltipFor(h.target)}
                onClick={() => onSelectTarget(h.target)}
              >
                <span>{h.label}</span>
              </button>
            );
          })}

          {/* Stick izquierdo animado (L3) */}
          <button
            type="button"
            className={`pad-stick ${activeTargets.has("XUSB_GAMEPAD_LEFT_THUMB") ? "active" : ""} ${captureTarget === "XUSB_GAMEPAD_LEFT_THUMB" ? "capturing" : ""}`}
            style={{
              left: "38.2%",
              top: "51.8%",
              transform: `translate(calc(-50% + ${lxOffset}px), calc(-50% + ${lyOffset}px))`,
            }}
            title={tooltipFor("XUSB_GAMEPAD_LEFT_THUMB")}
            onClick={() => onSelectTarget("XUSB_GAMEPAD_LEFT_THUMB")}
          >
            L3
          </button>

          {/* Stick derecho animado (R3) */}
          <button
            type="button"
            className={`pad-stick ${activeTargets.has("XUSB_GAMEPAD_RIGHT_THUMB") ? "active" : ""} ${captureTarget === "XUSB_GAMEPAD_RIGHT_THUMB" ? "capturing" : ""}`}
            style={{
              left: "61.8%",
              top: "51.8%",
              transform: `translate(calc(-50% + ${rxOffset}px), calc(-50% + ${ryOffset}px))`,
            }}
            title={tooltipFor("XUSB_GAMEPAD_RIGHT_THUMB")}
            onClick={() => onSelectTarget("XUSB_GAMEPAD_RIGHT_THUMB")}
          >
            R3
          </button>
        </div>
      </div>

      {/* Telemetría de vibración */}
      <div className="rumble-telemetry">
        <div className="rumble-header">
          <span className="pedal-label">VIBRACIÓN RECIBIDA DE CHIAKI</span>
          <span className="rumble-numbers">
            Grave <strong>{large}</strong> · Agudo <strong>{small}</strong>
          </span>
        </div>
        <div className="rumble-bars">
          <div className="meter-track">
            <div
              className="meter-fill meter-mint"
              style={{ width: `${(large / 255) * 100}%` }}
            />
          </div>
          <div className="meter-track">
            <div
              className="meter-fill meter-cyan"
              style={{ width: `${(small / 255) * 100}%` }}
            />
          </div>
        </div>
        <div className="sparkline" aria-hidden="true">
          {rumbleHistory.map((v, i) => (
            <div
              key={i}
              className="spark-bar"
              style={{ height: `${Math.max(6, Math.round((v / 255) * 100))}%` }}
            />
          ))}
        </div>
      </div>
    </div>
  );
};
