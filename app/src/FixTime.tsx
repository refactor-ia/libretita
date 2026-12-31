import { useEffect, useRef, useState } from "react";
import { api, type Point } from "./data";

const two = (n: number) => String(n).padStart(2, "0");
/** Local time, as the date field needs it. */
export const forField = (d: Date) => `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}T${two(d.getHours())}:${two(d.getMinutes())}`;

export function FixTime({ point, onClose, onSaved }: { point: Point; onClose: () => void; onSaved: () => Promise<void> }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [time, setTime] = useState(forField(point.at));
  const [problem, setProblem] = useState("");
  const [deleting, setDeleting] = useState(false);
  useEffect(() => dialog.current!.showModal(), []);
  const save = (value: string | null) => run(() => api.fixTime(point.id, value));
  async function run(work: () => Promise<void>) {
    try {
      await work();
      await onSaved();
      onClose();
    } catch (error) {
      setProblem(String(error));
    }
  }
  return (
    <dialog ref={dialog} onClose={onClose} aria-labelledby="fix-title">
      <form onSubmit={(event) => { event.preventDefault(); void save(time.replace("T", " ")); }}>
        <h2 id="fix-title">¿Cuándo fue la de {point.value}?</h2>
        <label htmlFor="fix">Día y hora</label>
        <input id="fix" type="datetime-local" value={time} max={forField(new Date())} onChange={(e) => setTime(e.target.value)} required />
        <p className="muted">{point.meterTime && !point.manual ? `El medidor dijo ${point.meterTime.slice(11)} del ${point.meterTime.slice(8, 10)}/${point.meterTime.slice(5, 7)}.` : point.manual ? "La anotaste a mano." : "Lo que dijo el medidor también queda guardado."}</p>
        <p role="alert">{problem}</p>
        <div className="actions">
          <button className="main">Guardar</button>
          <button type="button" className="second" onClick={onClose}>Cancelar</button>
          {point.meterTime && <button type="button" className="link" onClick={() => save(null)}>Volver a la {point.manual ? "primera" : "del medidor"}</button>}
          {point.manual && <button type="button" className="link" onClick={() => (deleting ? run(() => api.deleteManual(point.id)) : setDeleting(true))}>{deleting ? "Sí, borrarla para siempre" : "Borrar esta medición"}</button>}
        </div>
      </form>
    </dialog>
  );
}
