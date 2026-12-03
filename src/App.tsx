import React, { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  Activity,
  BookOpen,
  FolderKanban,
  Gauge,
  Grid2x2,
  Play,
  RotateCcw,
  Sliders,
  Square,
  Upload,
  Download,
  Crosshair,
  Trash2,
} from "lucide-react";
import {
  AXES_LIST,
  ConfigPayload,
  DEFAULT_SETTINGS,
  Mapping,
  Settings,
  StatusPayload,
  TARGET_DEFS,
  TARGET_MAP,
} from "./types";
import { WheelVisual } from "./components/WheelVisual";
import { DualSenseVisual } from "./components/DualSenseVisual";

type PageKey =
  | "panel"
  | "respuesta"
  | "asignaciones"
  | "perfiles"
  | "diagnostico"
  | "guia";

const PAGE_META: Record<PageKey, { title: string; subtitle: string }> = {
  panel: {
    title: "Tu volante, conectado.",
    subtitle: "Tu Logitech G27 y el mando virtual DualSense/Xbox en tiempo real.",
  },
  respuesta: {
    title: "Fuerza y respuesta",
    subtitle: "Ajusta el tacto. Los cambios se guardan y aplican automáticamente.",
  },
  asignaciones: {
    title: "Asignaciones",
    subtitle: "Elige un control del mando y pulsa el botón físico que lo activará.",
  },
  perfiles: {
    title: "Perfiles",
    subtitle: "Una configuración completa para cada juego o estilo de conducción.",
  },
  diagnostico: {
    title: "Diagnóstico",
    subtitle: "Comprueba la señal de vibración, eventos de Chiaki y el registro en vivo.",
  },
  guia: {
    title: "Guía rápida",
    subtitle: "De la conexión a la primera vuelta en Chiaki-ng.",
  },
};

const EMPTY_STATUS: StatusPayload = {
  connected: false,
  running: false,
  device: null,
  devices: [],
  report: {
    wheel: 0,
    gas: 0,
    brake: 0,
    left_y: 0,
    right_x: 0,
    right_y: 0,
    targets: [],
    buttons: [],
  },
  raw: null,
  rumble: [0, 0],
  events: 0,
  force: false,
  spring: false,
  engine: "",
  capture: false,
  capture_target: null,
  testing: false,
  led_mask: 0,
  hz: 250,
};

export function App() {
  const [page, setPage] = useState<PageKey>("panel");
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS);
  const [mapping, setMapping] = useState<Mapping>({
    device: null,
    axes: { wheel: "X", gas: "Y", brake: "R" },
    buttons: {},
  });
  const [profiles, setProfiles] = useState<string[]>([]);
  const [status, setStatus] = useState<StatusPayload>(EMPTY_STATUS);
  const [rumbleHistory, setRumbleHistory] = useState<number[]>(() =>
    Array(48).fill(0)
  );
  const [logs, setLogs] = useState<string[]>([]);
  const [notice, setNotice] = useState<{ text: string; error: boolean }>({
    text: "Listo para conectar tu G27. El puente no se inicia automáticamente.",
    error: false,
  });

  // Estado UI de Asignaciones y Perfiles
  const [selectedTarget, setSelectedTarget] = useState<string>("XUSB_GAMEPAD_A");
  const [selectedButton, setSelectedButton] = useState<number>(1);
  const [profileName, setProfileName] = useState<string>("Mi configuración");
  const [selectedProfile, setSelectedProfile] = useState<string>("");

  const settingsTimer = useRef<number | null>(null);
  const pendingSettings = useRef<Settings | null>(null);
  const logBoxRef = useRef<HTMLDivElement | null>(null);

  const pushLog = (msg: string, isError = false) => {
    const time = new Date().toLocaleTimeString("es-ES", { hour12: false });
    setLogs((prev) => [...prev.slice(-599), `${time}  ${msg}`]);
    setNotice({ text: msg, error: isError });
  };

  useEffect(() => {
    let active = true;
    const unlisteners: Array<() => void> = [];

    (async () => {
      unlisteners.push(
        await listen<ConfigPayload>("studio://config", (e) => {
          if (!active) return;
          setSettings(e.payload.settings);
          setMapping(e.payload.mapping);
          setProfiles(e.payload.profiles);
          setSelectedProfile((curr) =>
            curr && e.payload.profiles.includes(curr)
              ? curr
              : e.payload.profiles[0] ?? ""
          );
        })
      );
      unlisteners.push(
        await listen<StatusPayload>("studio://status", (e) => {
          if (!active) return;
          setStatus(e.payload);
          const peak = Math.max(e.payload.rumble[0], e.payload.rumble[1]);
          setRumbleHistory((prev) => [...prev.slice(1), peak]);
        })
      );
      unlisteners.push(
        await listen<string>("studio://log", (e) => {
          if (!active) return;
          pushLog(e.payload, false);
        })
      );
      unlisteners.push(
        await listen<string>("studio://error", (e) => {
          if (!active) return;
          pushLog(e.payload, true);
        })
      );

      await invoke("request_config").catch((err) =>
        pushLog(String(err), true)
      );
    })();

    return () => {
      active = false;
      unlisteners.forEach((fn) => fn());
    };
  }, []);

  useEffect(() => {
    if (logBoxRef.current) {
      logBoxRef.current.scrollTop = logBoxRef.current.scrollHeight;
    }
  }, [logs]);

  const cancelPendingSettings = () => {
    if (settingsTimer.current !== null) {
      window.clearTimeout(settingsTimer.current);
      settingsTimer.current = null;
    }
    pendingSettings.current = null;
  };

  const flushPendingSettings = async () => {
    const next = pendingSettings.current;
    cancelPendingSettings();
    if (next) {
      await invoke("update_settings", { settings: next }).catch((e) =>
        pushLog(String(e), true)
      );
    }
  };

  const queueSettings = (next: Settings, immediate = false) => {
    setSettings(next);
    cancelPendingSettings();
    if (immediate) {
      invoke("update_settings", { settings: next }).catch((e) =>
        pushLog(String(e), true)
      );
    } else {
      pendingSettings.current = next;
      settingsTimer.current = window.setTimeout(() => {
        settingsTimer.current = null;
        const toSend = pendingSettings.current;
        pendingSettings.current = null;
        if (toSend) {
          invoke("update_settings", { settings: toSend }).catch((e) =>
            pushLog(String(e), true)
          );
        }
      }, 180);
    }
  };

  const activeTargets = useMemo(() => {
    const set = new Set(status.report.targets);
    if (status.report.gas > 0) set.add("TRIGGER_R2");
    if (status.report.brake > 0) set.add("TRIGGER_L2");
    return set;
  }, [status.report]);

  const pressedSet = useMemo(
    () => new Set(status.report.buttons),
    [status.report.buttons]
  );

  const rumblePower = Math.max(status.rumble[0], status.rumble[1]) / 255;

  const handleToggleBridge = async () => {
    await flushPendingSettings();
    try {
      await invoke(status.running ? "stop_bridge" : "start_bridge");
    } catch (e) {
      pushLog(String(e), true);
    }
  };

  const handleQuickBind = async (targetId: string) => {
    setSelectedTarget(targetId);
    if (status.connected) {
      if (status.capture_target === targetId) {
        await invoke("cancel_capture").catch((e) => pushLog(String(e), true));
      } else {
        await invoke("capture_button", { target: targetId }).catch((e) =>
          pushLog(String(e), true)
        );
      }
    } else {
      setPage("asignaciones");
    }
  };

  const handleImportMap = async () => {
    const file = await open({
      filters: [{ name: "Mapeo G27", extensions: ["json"] }],
      multiple: false,
    });
    if (typeof file === "string") {
      await invoke("import_map", { path: file }).catch((e) =>
        pushLog(String(e), true)
      );
    }
  };

  const handleExportLog = async () => {
    const file = await save({
      defaultPath: "G27Studio-diagnostico.txt",
      filters: [{ name: "Diagnóstico", extensions: ["txt"] }],
    });
    if (file) {
      const content = [
        "G27 Studio 2.0 · Rust Native",
        new Date().toISOString(),
        `Ajustes: ${JSON.stringify(settings)}`,
        ...logs,
      ].join("\r\n");
      await invoke("export_diagnostics", { path: file, content })
        .then(() => setNotice({ text: "Diagnóstico exportado.", error: false }))
        .catch((e) => pushLog(String(e), true));
    }
  };

  const navItems: Array<{ key: PageKey; label: string; icon: React.ReactNode }> = [
    { key: "panel", label: "Panel en vivo", icon: <Gauge size={17} /> },
    { key: "respuesta", label: "Fuerza y respuesta", icon: <Sliders size={17} /> },
    { key: "asignaciones", label: "Asignaciones", icon: <Grid2x2 size={17} /> },
    { key: "perfiles", label: "Perfiles", icon: <FolderKanban size={17} /> },
    { key: "diagnostico", label: "Diagnóstico", icon: <Activity size={17} /> },
    { key: "guia", label: "Guía rápida", icon: <BookOpen size={17} /> },
  ];

  const currentAssignedTarget = mapping.buttons[String(selectedButton)];
  const currentAssignedLabel = currentAssignedTarget
    ? TARGET_MAP[currentAssignedTarget]?.label ?? currentAssignedTarget
    : "Sin asignación";

  return (
    <div className="app-shell">
      {/* Sidebar */}
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-title">G27</div>
          <div className="brand-sub">STUDIO</div>
        </div>

        <nav className="nav-list">
          {navItems.map((item) => (
            <button
              key={item.key}
              type="button"
              className={`nav-item ${page === item.key ? "active" : ""}`}
              onClick={() => setPage(item.key)}
            >
              {item.icon}
              <span>{item.label}</span>
            </button>
          ))}
        </nav>

        <div className="sidebar-footer">
          <span className="rust-badge">MOTOR NATIVO RUST · ~250 Hz</span>
          <span>LOCAL · WINDOWS</span>
          <span>v2.1.0 · Tauri</span>
        </div>
      </aside>

      {/* Main Content */}
      <main className="main-area">
        <header className="top-header">
          <div>
            <h1 className="page-title">{PAGE_META[page].title}</h1>
            <p className="page-subtitle">{PAGE_META[page].subtitle}</p>
          </div>
          <button
            type="button"
            className={`btn btn-start ${status.running ? "btn-danger" : "btn-primary"}`}
            disabled={!status.connected && !status.running}
            onClick={handleToggleBridge}
          >
            {status.running ? <Square size={15} /> : <Play size={15} />}
            {status.running ? "Detener puente" : "Iniciar puente"}
          </button>
        </header>

        {/* Status Cards */}
        <section className="status-strip">
          <div className="status-card">
            <div className="status-kicker">01 · DISPOSITIVO</div>
            <div className="status-val">
              <span className={`dot ${status.connected ? "on" : ""}`} />
              <span>
                {status.connected && status.device
                  ? status.device.name
                  : "Sin volante"}
              </span>
            </div>
          </div>
          <div className="status-card">
            <div className="status-kicker">02 · PUENTE</div>
            <div className="status-val">
              <span className={`dot ${status.running ? "on" : ""}`} />
              <span>
                {status.running ? "Activo · mando virtual" : "Detenido"}
              </span>
            </div>
          </div>
          <div className="status-card">
            <div className="status-kicker">03 · FUERZA</div>
            <div className="status-val">
              <span className={`dot ${status.force ? "on" : ""}`} />
              <span>
                {status.force
                  ? `${status.spring ? "Resorte + efectos" : "Efectos activos"} · ${status.engine.toUpperCase()}`
                  : "Sin efectos activos"}
              </span>
            </div>
          </div>
        </section>

        {/* Active Page */}
        <div className="page-scroll">
          {page === "panel" && (
            <>
              <div className="two-col">
                <div className="card">
                  <WheelVisual
                    wheel={status.report.wheel}
                    gas={status.report.gas}
                    brake={status.report.brake}
                    rumblePower={rumblePower}
                    connected={status.connected}
                    ledMask={status.led_mask}
                    ledMode={settings.led_mode}
                    onChangeLedMode={(mode) =>
                      queueSettings({ ...settings, led_mode: mode }, true)
                    }
                  />
                </div>
                <div className="card">
                  <DualSenseVisual
                    activeTargets={activeTargets}
                    wheel={status.report.wheel}
                    leftY={status.report.left_y}
                    rightX={status.report.right_x}
                    rightY={status.report.right_y}
                    rumble={status.rumble}
                    rumbleHistory={rumbleHistory}
                    buttonToTarget={mapping.buttons}
                    connected={status.connected}
                    captureTarget={status.capture_target}
                    onSelectTarget={handleQuickBind}
                    onCancelCapture={() =>
                      invoke("cancel_capture").catch((e) =>
                        pushLog(String(e), true)
                      )
                    }
                    onOpenMappings={(targetId) => {
                      invoke("cancel_capture").catch(() => {});
                      setSelectedTarget(targetId);
                      setPage("asignaciones");
                    }}
                  />
                </div>
              </div>

              <div className="card">
                <h2 className="card-title">A tu medida</h2>
                <p className="card-desc">
                  La dureza y la vibración tienen controles independientes. Empieza con los valores de referencia y afina desde ahí.
                </p>
                <div className="btn-row">
                  <button
                    type="button"
                    className="btn btn-primary"
                    onClick={() => setPage("respuesta")}
                  >
                    Ajustar respuesta →
                  </button>
                  <button
                    type="button"
                    className="btn"
                    onClick={() => setPage("asignaciones")}
                  >
                    Configurar botones
                  </button>
                  <button
                    type="button"
                    className="btn"
                    onClick={() =>
                      invoke("calibrate_pedals").catch((e) =>
                        pushLog(String(e), true)
                      )
                    }
                  >
                    Recalibrar pedales
                  </button>
                </div>
              </div>
            </>
          )}

          {page === "respuesta" && (
            <div className="two-col-equal">
              <div className="card">
                <h2 className="card-title">Fuerza y vibración</h2>
                <p className="card-desc">
                  Control independiente del centrado y de las señales de vibración recibidas de Chiaki-ng.
                </p>

                <div className="control-group">
                  <div className="control-top">
                    <span className="control-label">Dureza del centrado</span>
                    <span className="control-val">{settings.force} / 20</span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={20}
                    value={settings.force}
                    onChange={(e) =>
                      queueSettings({ ...settings, force: Number(e.target.value) })
                    }
                  />
                  <p className="control-help">
                    Resorte independiente; permanece activo aunque no haya vibración.
                  </p>
                </div>

                <div className="control-group">
                  <div className="control-top">
                    <span className="control-label">Intensidad de vibración</span>
                    <span className="control-val">{settings.vibration} %</span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    value={settings.vibration}
                    onChange={(e) =>
                      queueSettings({
                        ...settings,
                        vibration: Number(e.target.value),
                      })
                    }
                  />
                  <p className="control-help">
                    Límite máximo de la fuerza que producen las señales del juego.
                  </p>
                </div>

                <div className="control-group">
                  <div className="control-top">
                    <span className="control-label">Umbral de señal</span>
                    <span className="control-val">{settings.vibration_min} %</span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    value={settings.vibration_min}
                    onChange={(e) =>
                      queueSettings({
                        ...settings,
                        vibration_min: Number(e.target.value),
                      })
                    }
                  />
                  <p className="control-help">
                    0 conserva las vibraciones suaves. Subirlo elimina señales débiles.
                  </p>
                </div>

                <div className="control-group">
                  <div className="control-top">
                    <span className="control-label">Centrado</span>
                  </div>
                  <select
                    value={settings.centering}
                    onChange={(e) =>
                      queueSettings(
                        { ...settings, centering: e.target.value },
                        true
                      )
                    }
                  >
                    <option value="spring">Resorte permanente · recomendado</option>
                    <option value="native">Autocentrado del controlador</option>
                    <option value="off">Sin centrado</option>
                  </select>
                </div>

                <div className="control-group">
                  <div className="control-top">
                    <span className="control-label">Carácter de la vibración</span>
                  </div>
                  <select
                    value={settings.vibration_mode}
                    onChange={(e) =>
                      queueSettings(
                        { ...settings, vibration_mode: e.target.value },
                        true
                      )
                    }
                  >
                    <option value="scaled">Proporcional · recomendado</option>
                    <option value="max">Máximo</option>
                    <option value="buzz">Zumbido</option>
                    <option value="square">Cuadrada (SDK)</option>
                    <option value="dirt">Tierra (SDK)</option>
                    <option value="bumpy">Baches (SDK)</option>
                    <option value="shake">Sacudidas</option>
                  </select>
                </div>
              </div>

              <div className="card">
                <h2 className="card-title">Dirección y dispositivo</h2>
                <p className="card-desc">
                  Sensibilidad de giro, zona muerta central y selección de motor de fuerza.
                </p>

                <div className="control-group">
                  <div className="control-top">
                    <span className="control-label">Sensibilidad de dirección</span>
                    <span className="control-val">{settings.sensitivity} %</span>
                  </div>
                  <input
                    type="range"
                    min={25}
                    max={200}
                    value={settings.sensitivity}
                    onChange={(e) =>
                      queueSettings({
                        ...settings,
                        sensitivity: Number(e.target.value),
                      })
                    }
                  />
                  <p className="control-help">
                    100 % conserva el recorrido original del puente.
                  </p>
                </div>

                <div className="control-group">
                  <div className="control-top">
                    <span className="control-label">Zona muerta central</span>
                    <span className="control-val">{settings.deadzone} %</span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={25}
                    value={settings.deadzone}
                    onChange={(e) =>
                      queueSettings({
                        ...settings,
                        deadzone: Number(e.target.value),
                      })
                    }
                  />
                  <p className="control-help">
                    Ignora pequeños movimientos cerca del centro.
                  </p>
                </div>

                <label className="checkbox-row">
                  <input
                    type="checkbox"
                    checked={settings.invert}
                    onChange={(e) =>
                      queueSettings(
                        { ...settings, invert: e.target.checked },
                        true
                      )
                    }
                  />
                  <span>Invertir dirección</span>
                </label>

                <div className="control-group">
                  <div className="control-top">
                    <span className="control-label">Motor de fuerza</span>
                  </div>
                  <select
                    value={settings.engine}
                    onChange={(e) =>
                      queueSettings({ ...settings, engine: e.target.value }, true)
                    }
                  >
                    <option value="auto">Automático · SDL / Logitech</option>
                    <option value="sdl">SDL · DirectInput</option>
                    <option value="logitech">Logitech SDK</option>
                  </select>
                </div>

                <div className="control-group">
                  <div className="control-top">
                    <span className="control-label">Dispositivo de entrada</span>
                  </div>
                  <select
                    value={settings.device === null ? "" : String(settings.device)}
                    onChange={(e) =>
                      queueSettings(
                        {
                          ...settings,
                          device:
                            e.target.value === "" ? null : Number(e.target.value),
                        },
                        true
                      )
                    }
                  >
                    <option value="">Automático · Logitech G27</option>
                    {status.devices.map((d) => (
                      <option key={d.id} value={String(d.id)}>
                        {d.id} · {d.name}
                      </option>
                    ))}
                  </select>
                  <p className="control-help">
                    Cambiar el dispositivo detiene el puente. En SDL, los modos Tierra, Baches y Cuadrada usan onda senoidal.
                  </p>
                </div>

                <div style={{ marginTop: 20 }}>
                  <button
                    type="button"
                    className="btn"
                    onClick={() => {
                      cancelPendingSettings();
                      invoke("restore_defaults").catch((e) =>
                        pushLog(String(e), true)
                      );
                    }}
                  >
                    <RotateCcw size={15} /> Restaurar valores por defecto
                  </button>
                  <p className="control-help">
                    Dureza 16 · Vibración 80 · Umbral 0. El mapeo de botones se conserva.
                  </p>
                </div>
              </div>
            </div>
          )}

          {page === "asignaciones" && (
            <>
              <div className="card">
                <h2 className="card-title">1. Elige el control de destino</h2>
                <div className="btn-row" style={{ marginBottom: 12 }}>
                  <select
                    style={{ maxWidth: 340 }}
                    value={selectedTarget}
                    onChange={(e) => setSelectedTarget(e.target.value)}
                  >
                    {TARGET_DEFS.map((t) => (
                      <option key={t.id} value={t.id}>
                        {t.label}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    className="btn btn-primary"
                    onClick={() =>
                      invoke("capture_button", { target: selectedTarget }).catch(
                        (e) => pushLog(String(e), true)
                      )
                    }
                  >
                    <Crosshair size={15} /> Detectar pulsación física
                  </button>
                  {status.capture && (
                    <button
                      type="button"
                      className="btn btn-danger"
                      onClick={() => invoke("cancel_capture")}
                    >
                      Cancelar detección
                    </button>
                  )}
                </div>

                <p className="card-desc">
                  Botón físico <strong>{selectedButton}</strong> · Actual:{" "}
                  <strong>{currentAssignedLabel}</strong> → Destino:{" "}
                  <strong>{TARGET_MAP[selectedTarget]?.label}</strong>
                </p>

                <div className="physical-grid">
                  {Array.from({ length: 32 }, (_, idx) => {
                    const num = idx + 1;
                    const assigned = mapping.buttons[String(num)];
                    const short = assigned ? TARGET_MAP[assigned]?.ps ?? assigned : "—";
                    return (
                      <button
                        key={num}
                        type="button"
                        className={`phys-btn ${selectedButton === num ? "selected" : ""} ${pressedSet.has(num) ? "pressed" : ""}`}
                        onClick={() => setSelectedButton(num)}
                        title={
                          assigned
                            ? `Botón ${num} → ${TARGET_MAP[assigned]?.label ?? assigned}`
                            : `Botón ${num} (sin asignar)`
                        }
                      >
                        <span>{String(num).padStart(2, "0")}</span>
                        <small>{short}</small>
                      </button>
                    );
                  })}
                </div>

                <div className="btn-row">
                  <button
                    type="button"
                    className="btn btn-primary"
                    onClick={() =>
                      invoke("map_button", {
                        button: selectedButton,
                        target: selectedTarget,
                      }).catch((e) => pushLog(String(e), true))
                    }
                  >
                    Asignar botón {selectedButton}
                  </button>
                  <button
                    type="button"
                    className="btn"
                    onClick={() =>
                      invoke("map_button", {
                        button: selectedButton,
                        target: null,
                      }).catch((e) => pushLog(String(e), true))
                    }
                  >
                    Quitar asignación
                  </button>
                </div>
              </div>

              <div className="card">
                <h2 className="card-title">2. Ejes y pedales</h2>
                <p className="card-desc">
                  Mueve un solo eje durante la detección (4 s). Recalibra el reposo con los pedales sueltos.
                </p>
                <div className="axes-grid">
                  {(
                    [
                      ["wheel", "Dirección"],
                      ["gas", "Acelerador"],
                      ["brake", "Freno"],
                    ] as const
                  ).map(([role, label]) => (
                    <div key={role} className="axis-box">
                      <span className="control-label">{label}</span>
                      <select
                        value={mapping.axes[role]}
                        onChange={(e) => {
                          const nextAxes = {
                            ...mapping.axes,
                            [role]: e.target.value,
                          };
                          invoke("set_axes", { axes: nextAxes }).catch((err) =>
                            pushLog(String(err), true)
                          );
                        }}
                      >
                        {AXES_LIST.map((ax) => (
                          <option key={ax} value={ax}>
                            Eje {ax}
                          </option>
                        ))}
                      </select>
                      <button
                        type="button"
                        className="btn"
                        onClick={() =>
                          invoke("learn_axis", { role }).catch((e) =>
                            pushLog(String(e), true)
                          )
                        }
                      >
                        Detectar eje
                      </button>
                    </div>
                  ))}
                </div>

                <div className="btn-row">
                  <button
                    type="button"
                    className="btn"
                    onClick={() => invoke("calibrate_pedals")}
                  >
                    Recalibrar reposo
                  </button>
                  <button
                    type="button"
                    className="btn"
                    onClick={handleImportMap}
                  >
                    <Upload size={15} /> Importar g27_map.json
                  </button>
                  <button
                    type="button"
                    className="btn btn-danger"
                    onClick={() => {
                      if (
                        window.confirm(
                          "¿Restaurar ejes y botones originales? Los ajustes de fuerza se conservan."
                        )
                      ) {
                        invoke("reset_mapping");
                      }
                    }}
                  >
                    Restaurar mapeo
                  </button>
                </div>
              </div>
            </>
          )}

          {page === "perfiles" && (
            <div className="card">
              <h2 className="card-title">Guarda tu configuración</h2>
              <p className="card-desc">
                Cada perfil incluye fuerza, vibración, dirección y asignaciones. Guardar con el mismo nombre reemplaza ese perfil.
              </p>
              <div className="btn-row" style={{ marginBottom: 24 }}>
                <input
                  type="text"
                  maxLength={50}
                  style={{ maxWidth: 340 }}
                  value={profileName}
                  onChange={(e) => setProfileName(e.target.value)}
                  placeholder="Nombre del perfil (ej. Gran Turismo 7)"
                />
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={async () => {
                    await flushPendingSettings();
                    invoke("save_profile", { name: profileName }).catch((e) =>
                      pushLog(String(e), true)
                    );
                  }}
                >
                  Guardar perfil actual
                </button>
              </div>

              <h3 className="card-title">Perfiles guardados</h3>
              <div className="btn-row" style={{ marginTop: 10 }}>
                <select
                  style={{ maxWidth: 340 }}
                  value={selectedProfile}
                  onChange={(e) => setSelectedProfile(e.target.value)}
                >
                  {profiles.length === 0 && (
                    <option value="">(Sin perfiles guardados)</option>
                  )}
                  {profiles.map((p) => (
                    <option key={p} value={p}>
                      {p}
                    </option>
                  ))}
                </select>
                <button
                  type="button"
                  className="btn"
                  disabled={!selectedProfile}
                  onClick={() => {
                    cancelPendingSettings();
                    invoke("load_profile", { name: selectedProfile }).catch(
                      (e) => pushLog(String(e), true)
                    );
                  }}
                >
                  Cargar perfil
                </button>
                <button
                  type="button"
                  className="btn btn-danger"
                  disabled={!selectedProfile}
                  onClick={() => {
                    if (
                      selectedProfile &&
                      window.confirm(`¿Eliminar el perfil "${selectedProfile}"?`)
                    ) {
                      invoke("delete_profile", { name: selectedProfile });
                    }
                  }}
                >
                  <Trash2 size={15} /> Eliminar
                </button>
              </div>
              <p className="control-help" style={{ marginTop: 18 }}>
                Compatible 100 % con %LOCALAPPDATA%\G27Studio\settings.json de la versión anterior.
              </p>
            </div>
          )}

          {page === "diagnostico" && (
            <>
              <div className="card">
                <h2 className="card-title">Prueba de vibración</h2>
                <p className="card-desc">
                  Cada prueba dura 1,5 segundos y puede mover el volante. Conserva tu ajuste de centrado e intensidad. También funciona con el puente detenido.
                </p>
                <div className="btn-row" style={{ marginBottom: 14 }}>
                  {(
                    [
                      [5, "Muy suave"],
                      [15, "Suave"],
                      [60, "Media"],
                      [130, "Alta"],
                      [255, "Máxima"],
                    ] as const
                  ).map(([level, label]) => (
                    <button
                      key={level}
                      type="button"
                      className="btn"
                      onClick={async () => {
                        await flushPendingSettings();
                        invoke("test_vibration", { level }).catch((e) =>
                          pushLog(String(e), true)
                        );
                      }}
                    >
                      {label}
                    </button>
                  ))}
                  <button
                    type="button"
                    className="btn btn-danger"
                    onClick={() => invoke("stop_bridge")}
                  >
                    <Square size={14} /> Detener todos los efectos
                  </button>
                </div>
                <div className="steering-value" style={{ justifyContent: "flex-start" }}>
                  <strong>{status.events}</strong>
                  <span>eventos de vibración recibidos de Chiaki-ng</span>
                </div>
              </div>

              <div className="card">
                <div className="btn-row" style={{ marginBottom: 12 }}>
                  <button
                    type="button"
                    className="btn"
                    onClick={handleExportLog}
                  >
                    <Download size={15} /> Exportar diagnóstico
                  </button>
                  <button
                    type="button"
                    className="btn"
                    onClick={() => setLogs([])}
                  >
                    Limpiar registro
                  </button>
                </div>
                <div className="log-box" ref={logBoxRef}>
                  {logs.length ? logs.join("\n") : "Sin eventos registrados todavía."}
                </div>
              </div>
            </>
          )}

          {page === "guia" && (
            <div className="card">
              <div className="guide-block">
                <h3>01 · Conecta y comprueba</h3>
                <p>
                  Conecta el Logitech G27. El panel en vivo muestra el giro real del volante y los pedales sin activar fuerzas. Suelta los pedales para calibrar su reposo.
                </p>
              </div>
              <div className="guide-block">
                <h3>02 · Inicia el puente</h3>
                <p>
                  Pulsa «Iniciar puente» y abre Chiaki-ng. Selecciona el mando Xbox 360 virtual y activa la vibración. ViGEmBus debe estar instalado en Windows.
                </p>
              </div>
              <div className="guide-block">
                <h3>03 · Ajusta el tacto</h3>
                <p>
                  La dureza por defecto es 16/20, vibración 80/100 y umbral 0. Usa «Resorte permanente» para mantener centrado y vibración simultáneamente.
                </p>
              </div>
              <div className="guide-block">
                <h3>04 · Botones, joystick derecho y panel táctil</h3>
                <p>
                  Haz clic sobre cualquier botón de la foto del DualSense para asignarlo. El panel táctil envía la tecla T únicamente cuando Chiaki-ng está en primer plano.
                </p>
              </div>
              <div className="guide-block">
                <h3>Acerca de G27 Studio 2.0 (Rust)</h3>
                <p>
                  Reescrito en Rust nativo + Tauri v2: bucle hardware dedicado a 250 Hz sin Python portátil, menor latencia, un solo ejecutable y compatibilidad total con tu configuración y perfiles existentes.
                </p>
              </div>
            </div>
          )}
        </div>

        {/* Footer notice */}
        <footer className={`notice-bar ${notice.error ? "error" : ""}`}>
          <span>{notice.text}</span>
          <span className="hz-tag">MOTOR {status.hz} Hz</span>
        </footer>
      </main>
    </div>
  );
}

export default App;
