import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Backup, Recover } from "./Backup";
import { api, example, inApp, points, type Point, type Reading } from "./data";
import { Doubt } from "./Doubt";
import { FixTime, forField } from "./FixTime";
import { Notebook } from "./Notebook";
import { River } from "./River";
import { WriteDown } from "./WriteDown";

type Meter = { state: "waiting" | "reading" | "done" | "error"; text: string };
const howLong = (minutes: number) => (minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h${minutes % 60 ? ` ${minutes % 60} min` : ""}`);
const WAITING: Meter = { state: "waiting", text: "Esperando tu medidor" };

export function App() {
  const [readings, setReadings] = useState<Reading[] | null>(null);
  const [demo, setDemo] = useState(!inApp);
  const [meter, setMeter] = useState(WAITING);
  const [oldHistory, setOldHistory] = useState(false);
  const [notice, setNotice] = useState<{ text: string; bad?: boolean } | null>(null);
  const [light, setLight] = useState(() => localStorage.getItem("theme") === "light");
  const [view, setView] = useState<"curve" | "notebook" | "backup">("curve");
  const [locked, setLocked] = useState(false);
  const [failed, setFailed] = useState("");
  const [codeKept, setCodeKept] = useState(() => localStorage.getItem("code-kept") === "yes");
  const [doubting, setDoubting] = useState(false);
  const [writing, setWriting] = useState(false);
  const [editing, setEditing] = useState<Point | null>(null);
  const [clockError, setClockError] = useState<{ minutes: number; newest: number } | null>(null);
  const connected = useRef(false);

  const attempt = useCallback(async (work: () => Promise<string | null>) => {
    try {
      const text = await work();
      setNotice(text ? { text } : null);
    } catch (error) {
      setNotice({ text: String(error), bad: true });
    }
  }, []);

  const sync = useCallback(async () => {
    setMeter({ state: "reading", text: "Leyendo tu medidor" });
    try {
      const { added, clock_error, newest } = await api.sync();
      setClockError(added && clock_error !== null && newest !== null ? { minutes: clock_error, newest } : null);
      const saved = await api.load();
      const last = saved.find((r) => r.id === newest);
      setReadings(saved);
      setDemo(false);
      setMeter({ state: "done", text: added === 0 ? "Todo al día" : (added === 1 ? "1 medición nueva" : `${added} mediciones nuevas`) + (last ? `, ${added === 1 ? "de" : "la última de"} las ${last.time.slice(11)}${forField(new Date()).startsWith(last.time.slice(0, 10)) ? "" : ` del ${Number(last.time.slice(8, 10))}/${Number(last.time.slice(5, 7))}`}` : "") });
    } catch (error) {
      setMeter({ state: "error", text: String(error) });
    }
  }, []);

  const start = useCallback(async () => {
    setFailed("");
    try {
      const lost = await api.needsCode();
      setLocked(lost);
      if (!lost) setReadings(await api.load());
      setOldHistory(await api.hasOldHistory());
    } catch (error) {
      setFailed(String(error));
    }
  }, []);

  useEffect(() => {
    document.documentElement.dataset.theme = light ? "light" : "dark";
    localStorage.setItem("theme", light ? "light" : "dark");
  }, [light]);

  useEffect(() => {
    if (!inApp) return;
    void start();
    // Plugging the meter in is enough: it is read once per connection.
    let stopped = false;
    const watch = async () => {
      const now = await api.meterConnected().catch(() => false);
      if (now && !connected.current) {
        connected.current = true;
        await sync();
      } else if (!now && connected.current) {
        connected.current = false;
        setMeter((meter) => (meter.state === "error" ? meter : WAITING)); // keep what went wrong in sight
      }
      if (!stopped) setTimeout(watch, 1500);
    };
    void watch();
    return () => void (stopped = true);
  }, [start, sync]);

  const reload = async () => {
    setReadings(await api.load());
    setDemo(false);
    setLocked(false);
  };
  const keepCode = () => {
    localStorage.setItem("code-kept", "yes");
    setCodeKept(true);
    setView("curve");
  };
  const bringOld = () => attempt(async () => {
    const added = await api.importOldHistory();
    setReadings(await api.load());
    return added ? `Listo: traje ${added} mediciones. Tu archivo anterior quedó igual.` : "Ya estaban todas acá.";
  });
  const save = () => attempt(async () => ((await api.exportCsv()) ? "Archivo guardado. Ese archivo no está cifrado: cuidalo." : null));

  const all = useMemo(() => points(demo ? example() : (readings ?? [])), [demo, readings]);
  return (
    <>
      <header>
        <span className="brand">libretita<i>_</i></span>
        <div className={`meter ${meter.state}`} role="status">
          <span className="light" />
          {demo && !inApp ? "Ejemplo" : meter.text}
          {meter.state === "error" && <button className="link" onClick={sync}>Probar de nuevo</button>}
        </div>
        {all.length > 0 && (
          <div className="switch views" role="group" aria-label="Vista">
            <button aria-pressed={view === "curve"} onClick={() => setView("curve")}>Curva</button>
            <button aria-pressed={view === "notebook"} onClick={() => setView("notebook")}>Cuaderno</button>
          </div>
        )}
        {inApp && !demo && !locked && readings && <button className="main write" onClick={() => setWriting(true)}>Anotar</button>}
        <nav>
          {inApp && !demo && !locked && <button className="quiet" onClick={() => setView("backup")}>Copia de seguridad</button>}
          {all.length > 0 && !demo && <button className="quiet" onClick={save}>Exportar</button>}
          {all.length > 0 && view === "notebook" && <button className="quiet" onClick={() => window.print()}>Imprimir</button>}
          {inApp && !demo && !locked && (readings?.length ?? 0) > 0 && <button className="quiet" onClick={() => { setDemo(true); if (view === "backup") setView("curve"); }}>Ver ejemplo</button>}
          <button className="quiet" onClick={() => setLight(!light)}>{light ? "Modo oscuro" : "Modo claro"}</button>
        </nav>
      </header>
      <div className="notices">
        {demo && (
          <p className="notice example">
            Estos datos son inventados.
            {inApp && <button className="link" onClick={() => setDemo(false)}>Volver a lo mío</button>}
          </p>
        )}
        {inApp && !demo && !codeKept && all.length > 0 && view !== "backup" && (
          <p className="notice">
            Para no perder tu historial si algo le pasa a esta computadora, guardá un código y una copia.
            <button className="link" onClick={() => setView("backup")}>Hacerlo ahora</button>
          </p>
        )}
        {clockError !== null && !demo && all.length > 0 && (
          <p className="notice bad" role="alert">
            El reloj de tu medidor {clockError.minutes < 0 ? "atrasa" : "adelanta"} por lo menos {howLong(Math.abs(clockError.minutes))}. Ponelo en hora desde sus ajustes.
            <button className="link" onClick={() => attempt(async () => {
              await api.fixTime(clockError.newest, forField(new Date()).replace("T", " "));
              await reload();
              setClockError(null);
              return "Listo: la última quedó con la hora de ahora. Las otras podés corregirlas tocando su hora en el Cuaderno.";
            })}>Me medí recién: usar la hora de ahora</button>
            <button className="link" onClick={() => { setClockError(null); setView("notebook"); }}>Corregir a mano</button>
          </p>
        )}
        {notice && (
          <p className={`notice ${notice.bad ? "bad" : ""}`} role="alert">
            {notice.text}<button className="link" onClick={() => setNotice(null)}>Cerrar</button>
          </p>
        )}
      </div>
      {failed ? (
        <main className="welcome">
          <h1>No pude abrir tu historial.</h1>
          <p role="alert">{failed} No borré ni cambié nada.</p>
          <div className="actions"><button className="main" onClick={start}>Probar de nuevo</button></div>
        </main>
      ) : locked ? <Recover onRestored={reload} />
        : view === "backup" && !demo ? <Backup onRestored={reload} onKept={keepCode} bringOld={oldHistory ? bringOld : undefined} />
        : all.length === 0 ? readings && <Welcome oldHistory={oldHistory} bringOld={bringOld} demo={() => setDemo(true)} />
        : view === "notebook" ? <Notebook all={all} onEdit={inApp && !demo ? setEditing : undefined} onDoubt={inApp && !demo ? () => setDoubting(true) : undefined} /> : <River all={all} light={light} />}
      {doubting && <Doubt marked={all.some((p) => p.doubtful)} onClose={() => setDoubting(false)} onSaved={async (marked) => {
        await reload();
        setNotice({ text: marked ? `Horas dudosas: ${marked}.` : "No quedó ninguna hora marcada como dudosa." });
      }} />}
      {writing && <WriteDown onClose={() => setWriting(false)} onSaved={reload} />}
      {editing && <FixTime key={editing.id} point={editing} onClose={() => setEditing(null)} onSaved={reload} />}
    </>
  );
}

function Welcome({ oldHistory, bringOld, demo }: { oldHistory: boolean; bringOld: () => void; demo: () => void }) {
  return (
    <main className="welcome">
      <h1>Conectá tu medidor y se anota <em>solo.</em></h1>
      <p>Enchufalo a esta computadora con un cable USB de datos. Cuando la pantalla del medidor diga PC, Libretita copia tus mediciones.</p>
      <p className="small">Tu historial queda cifrado en esta computadora. No se envía a ningún lado.</p>
      <div className="actions">
        {oldHistory && <button className="main" onClick={bringOld}>Traer mi historial anterior</button>}
        <button className={oldHistory ? "second" : "main"} onClick={demo}>Ver un ejemplo</button>
      </div>
    </main>
  );
}
