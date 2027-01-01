import { useEffect, useRef, useState } from "react";
import { api } from "./data";
import { forField } from "./FixTime";

export function Doubt({ marked, onClose, onSaved }: { marked: boolean; onClose: () => void; onSaved: (marked: number) => Promise<void> }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [until, setUntil] = useState(() => forField(new Date()));
  const [problem, setProblem] = useState("");
  useEffect(() => dialog.current!.showModal(), []);
  async function save(time: string | null) {
    try {
      await onSaved(await api.doubtUntil(time));
      onClose();
    } catch (error) {
      setProblem(String(error));
    }
  }
  return (
    <dialog ref={dialog} onClose={onClose} aria-labelledby="doubt-title">
      <form onSubmit={(event) => { event.preventDefault(); void save(until.replace("T", " ")); }}>
        <h2 id="doubt-title">Marcar horas dudosas.</h2>
        <p className="muted">Las mediciones del aparato hasta ese momento van a llevar un signo de pregunta, también al imprimir. No cambia ningún valor ni hora, y no toca las que ya corregiste.</p>
        <label htmlFor="until">Dudosas hasta</label>
        <input id="until" type="datetime-local" value={until} max={forField(new Date())} onChange={(e) => setUntil(e.target.value)} required />
        <p role="alert">{problem}</p>
        <div className="actions">
          <button className="main">Marcar</button>
          <button type="button" className="second" onClick={onClose}>Cancelar</button>
          {marked && <button type="button" className="link" onClick={() => save(null)}>Quitar las marcas</button>}
        </div>
      </form>
    </dialog>
  );
}
