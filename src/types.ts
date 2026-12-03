export interface Settings {
  force: number;
  vibration: number;
  vibration_min: number;
  vibration_mode: string;
  centering: string;
  engine: string;
  deadzone: number;
  sensitivity: number;
  invert: boolean;
  device: number | null;
  led_mode: string;
}

export interface AxesConfig {
  wheel: string;
  gas: string;
  brake: string;
}

export interface Mapping {
  device: number | null;
  axes: AxesConfig;
  buttons: Record<string, string>;
}

export interface ConfigPayload {
  settings: Settings;
  mapping: Mapping;
  profiles: string[];
}

export interface DeviceInfo {
  id: number;
  name: string;
  mid: number;
  pid: number;
  buttons: number;
}

export interface ReportPayload {
  wheel: number;
  gas: number;
  brake: number;
  left_y: number;
  right_x: number;
  right_y: number;
  targets: string[];
  buttons: number[];
}

export interface RawState {
  X: number;
  Y: number;
  Z: number;
  R: number;
  U: number;
  V: number;
  pov: number;
  buttons: number;
}

export interface StatusPayload {
  connected: boolean;
  running: boolean;
  device: DeviceInfo | null;
  devices: DeviceInfo[];
  report: ReportPayload;
  raw: RawState | null;
  rumble: [number, number];
  events: number;
  force: boolean;
  spring: boolean;
  engine: string;
  capture: boolean;
  capture_target: string | null;
  testing: boolean;
  led_mask: number;
  hz: number;
}

export interface TargetDef {
  id: string;
  label: string;
  ps: string;
  xbox: string;
}

export const TARGET_DEFS: TargetDef[] = [
  { id: "XUSB_GAMEPAD_A", label: "Cruz (×) · A", ps: "×", xbox: "A" },
  { id: "XUSB_GAMEPAD_B", label: "Círculo (○) · B", ps: "○", xbox: "B" },
  { id: "XUSB_GAMEPAD_X", label: "Cuadrado (□) · X", ps: "□", xbox: "X" },
  { id: "XUSB_GAMEPAD_Y", label: "Triángulo (△) · Y", ps: "△", xbox: "Y" },
  { id: "XUSB_GAMEPAD_LEFT_SHOULDER", label: "L1 · LB", ps: "L1", xbox: "LB" },
  { id: "XUSB_GAMEPAD_RIGHT_SHOULDER", label: "R1 · RB", ps: "R1", xbox: "RB" },
  { id: "XUSB_GAMEPAD_BACK", label: "Create / Share · Back", ps: "Share", xbox: "Back" },
  { id: "XUSB_GAMEPAD_START", label: "Options · Start", ps: "Options", xbox: "Start" },
  { id: "XUSB_GAMEPAD_LEFT_THUMB", label: "L3 (clic stick izq.)", ps: "L3", xbox: "L3" },
  { id: "XUSB_GAMEPAD_RIGHT_THUMB", label: "R3 (clic stick der.)", ps: "R3", xbox: "R3" },
  { id: "LS_UP", label: "Stick izquierdo ↑", ps: "L↑", xbox: "LS↑" },
  { id: "LS_DOWN", label: "Stick izquierdo ↓", ps: "L↓", xbox: "LS↓" },
  { id: "XUSB_GAMEPAD_GUIDE", label: "Botón PS · Guide", ps: "PS", xbox: "Guide" },
  { id: "TRIGGER_R2", label: "R2 · Acelerador (RT)", ps: "R2", xbox: "RT" },
  { id: "TRIGGER_L2", label: "L2 · Freno (LT)", ps: "L2", xbox: "LT" },
  { id: "XUSB_GAMEPAD_DPAD_UP", label: "Cruceta ↑", ps: "↑", xbox: "D↑" },
  { id: "XUSB_GAMEPAD_DPAD_DOWN", label: "Cruceta ↓", ps: "↓", xbox: "D↓" },
  { id: "XUSB_GAMEPAD_DPAD_LEFT", label: "Cruceta ←", ps: "←", xbox: "D←" },
  { id: "XUSB_GAMEPAD_DPAD_RIGHT", label: "Cruceta →", ps: "→", xbox: "D→" },
  { id: "RS_UP", label: "Joystick derecho · Arriba ↑", ps: "R↑", xbox: "RS↑" },
  { id: "RS_DOWN", label: "Joystick derecho · Abajo ↓", ps: "R↓", xbox: "RS↓" },
  { id: "RS_LEFT", label: "Joystick derecho · Izquierda ←", ps: "R←", xbox: "RS←" },
  { id: "RS_RIGHT", label: "Joystick derecho · Derecha →", ps: "R→", xbox: "RS→" },
  { id: "TOUCHPAD", label: "Panel táctil · Clic (T en Chiaki)", ps: "Panel", xbox: "T" },
];

export const TARGET_MAP: Record<string, TargetDef> = Object.fromEntries(
  TARGET_DEFS.map((t) => [t.id, t])
);

export const DEFAULT_SETTINGS: Settings = {
  force: 16,
  vibration: 80,
  vibration_min: 0,
  vibration_mode: "scaled",
  centering: "spring",
  engine: "auto",
  deadzone: 0,
  sensitivity: 100,
  invert: false,
  device: null,
  led_mode: "throttle",
};

export const AXES_LIST = ["X", "Y", "Z", "R", "U", "V"] as const;
