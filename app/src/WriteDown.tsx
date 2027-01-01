import { useEffect, useRef, useState } from "react";
import { api } from "./data";
import { forField } from "./FixTime";

export function WriteDown({ onClose, onSaved }: { onClose: () => void; onSaved: () => Promise<void> }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [value, setValue] = useState("");
  const [time, setTime] = useState(() => forField(new Date()));
  const [problem, setProblem] = useState("");
  useEffect(() => dialog.current!.showModal(), []);
  async function save(event: React.FormEvent) {
    event.preventDefault();
    try {
      if (!(await api.writeDown(value, time.replace("T", " ")))) return setProblem("Esa ya la tenías anotada.");
      await onSaved();
      onClose();
    } catch (error) {
      setProblem(String(error));
    }
  }
  return (
    <dialog ref={dialog} onClose={onClose} aria-labelledby="write-title">
      <form onSubmit={save}>
        <h2 id="write-title">Anotar una medición.</h2>
        <label htmlFor="value">Glucosa en mg/dL</label>
        <input id="value" className="value" inputMode="numeric" autoComplete="off" autoFocus value={value} onChange={(e) => setValue(e.target.value)} required />
        <label htmlFor="when">Día y hora</label>
        <input id="when" type="datetime-local" value={time} max={forField(new Date())} onChange={(e) => setTime(e.target.value)} required />
        <p role="alert">{problem}</p>
        <div className="actions">
          <button className="main">Anotar</button>
          <button type="button" className="second" onClick={onClose}>Cancelar</button>
        </div>
      </form>
    </dialog>
  );
}
