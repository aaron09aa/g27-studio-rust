import React from "react";
import wheelImg from "../assets/g27-wheel.jpg";

interface Props {
  wheel: number; // -32768..32767
  gas: number; // 0..255
  brake: number; // 0..255
  rumblePower: number; // 0..1
  connected: boolean;
  ledMask: number; // 5-bit mask 0..31
  ledMode: string;
  onChangeLedMode: (mode: string) => void;
}

const LED_SLOTS = [
  { bit: 0, color: "green" },
  { bit: 1, color: "green" },
  { bit: 2, color: "amber" },
  { bit: 3, color: "amber" },
  { bit: 4, color: "red" },
  { bit: 4, color: "red" },
  { bit: 3, color: "amber" },
  { bit: 2, color: "amber" },
  { bit: 1, color: "green" },
  { bit: 0, color: "green" },
] as const;

export const WheelVisual: React.FC<Props> = ({
  wheel,
  gas,
  brake,
  rumblePower,
  connected,
  ledMask,
  ledMode,
  onChangeLedMode,
}) => {
  const norm = Math.max(-1, Math.min(1, wheel / 32767));
  const deg = norm * 180;
  const pct = Math.round(norm * 100);
  const gasPct = Math.round((gas / 255) * 100);
  const brakePct = Math.round((brake / 255) * 100);

  return (
    <div className="visual-panel">
      <div className="visual-header">
        <span className="section-kicker">LOGITECH G27</span>
        <span className={`pill ${connected ? "pill-ok" : "pill-muted"}`}>
          {connected ? "Conectado" : "En espera"}
        </span>
      </div>

      <div className="wheel-stage">
        <div
          className={`wheel-ring ${rumblePower > 0.05 ? "rumbling" : ""}`}
          style={{
            boxShadow:
              rumblePower > 0.05
                ? `0 0 ${16 + rumblePower * 28}px rgba(78, 224, 181, ${0.18 + rumblePower * 0.35})`
                : undefined,
          }}
        >
          <img
            src={wheelImg}
            alt="Logitech G27"
            className="wheel-photo"
            draggable={false}
            style={{
              transform: `rotate(${deg.toFixed(1)}deg)`,
            }}
          />
          <div className="wheel-center-tick" />
        </div>
      </div>

      <div className="led-row">
        <div className="led-strip" title="Estado en vivo de los LEDs RPM del Logitech G27">
          {LED_SLOTS.map((slot, idx) => {
            const lit = (ledMask & (1 << slot.bit)) !== 0;
            return (
              <span
                key={idx}
                className={`led-dot led-${slot.color} ${lit ? "lit" : ""}`}
              />
            );
          })}
        </div>
        <select
          className="led-select"
          value={ledMode}
          onChange={(e) => onChangeLedMode(e.target.value)}
          title="Modo de los LEDs físicos del Logitech G27 (funciona también en ATS/ETS2 sin iniciar el puente)"
        >
          <option value="throttle">LEDs: Acelerador</option>
          <option value="always">LEDs: Siempre encendidos</option>
          <option value="rumble">LEDs: Vibración</option>
          <option value="off">LEDs: Apagados</option>
        </select>
      </div>

      <div className="steering-readout">
        <div className="steering-bar-track">
          <div className="steering-bar-center" />
          <div
            className="steering-bar-fill"
            style={{
              left: norm >= 0 ? "50%" : `${50 + norm * 50}%`,
              width: `${Math.abs(norm) * 50}%`,
            }}
          />
        </div>
        <div className="steering-value">
          <strong>{pct > 0 ? `+${pct}` : pct} %</strong>
          <span>dirección ({Math.round(deg)}°)</span>
        </div>
      </div>

      <div className="pedals-grid">
        <div className="pedal-card">
          <div className="pedal-top">
            <span className="pedal-label">ACELERADOR · R2</span>
            <span className="pedal-pct pedal-gas">{gasPct} %</span>
          </div>
          <div className="meter-track">
            <div
              className="meter-fill meter-gas"
              style={{ width: `${gasPct}%` }}
            />
          </div>
        </div>
        <div className="pedal-card">
          <div className="pedal-top">
            <span className="pedal-label">FRENO · L2</span>
            <span className="pedal-pct pedal-brake">{brakePct} %</span>
          </div>
          <div className="meter-track">
            <div
              className="meter-fill meter-brake"
              style={{ width: `${brakePct}%` }}
            />
          </div>
        </div>
      </div>
    </div>
  );
};
