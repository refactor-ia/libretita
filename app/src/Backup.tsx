import { useEffect, useState } from "react";
import { api } from "./data";

type Props = { onRestored: () => Promise<void>; onKept: () => void; bringOld?: () => void };

function CodeForm({ action, onSubmit }: { action: string; onSubmit: (code: string) => Promise<string> }) {
  const [code, setCode] = useState("");
  const [result, setResult] = useState("");
  async function submit(event: React.FormEvent) {
    event.preventDefault();
    setResult("");
    setResult(await onSubmit(code).catch(String));
  }
  return (
    <form onSubmit={submit}>
      <label htmlFor="code">Código de recuperación</label>
      <textarea id="code" rows={2} value={code} onChange={(e) => setCode(e.target.value)} autoComplete="off" spellCheck={false} required />
      <button className="second">{action}</button>
      <p role="status">{result}</p>
    </form>
  );
}

/** Shown when the keychain lost the key of an existing history. */
export function Recover({ onRestored }: { onRestored: () => Promise<void> }) {
  return (
    <main className="welcome">
      <h1>Necesito tu código de <em>recuperación.</em></h1>
      <p>Tu historial sigue acá, pero esta computadora perdió la clave que lo abre. Escribí el código que guardaste.</p>
      <CodeForm action="Abrir mi historial" onSubmit={async (code) => {
        await api.recover(code);
        await onRestored();
        return "";
      }} />
    </main>
  );
}

export function Backup({ onRestored, onKept, bringOld }: Props) {
  const [code, setCode] = useState("");
  const [message, setMessage] = useState("");
  useEffect(() => void api.recoveryCode().then(setCode, (error) => setMessage(String(error))), []);
  const run = (work: () => Promise<string>) => work().then(setMessage, (error) => setMessage(String(error)));
  return (
    <main className="backup">
      <h1>Que no se pierda.</h1>
      <section>
        <h2>1. Guardá tu código.</h2>
        <p>Es la llave de tus copias. Sin él, nadie puede abrirlas, ni vos. Anotalo en papel o guardalo donde tengas tus contraseñas. No se lo pases a nadie.</p>
        <p className="code">{code || "..."}</p>
        <div className="actions">
          <button className="second" onClick={() => run(async () => { await navigator.clipboard.writeText(code); return "Código copiado."; })}>Copiar</button>
        </div>
      </section>
      <section>
        <h2>2. Guardá una copia.</h2>
        <p>Está cifrada: hace falta tu código para abrirla. Ponela en un pendrive o en tu nube, lejos del código. Repetilo cada tanto, para incluir lo nuevo.</p>
        <button className="second" onClick={() => run(async () => ((await api.saveBackup()) ? "Copia guardada." : ""))}>Guardar una copia</button>
      </section>
      <div className="actions">
        <button className="main" onClick={onKept}>Ya guardé las dos cosas</button>
        <p role="status">{message}</p>
      </div>
      <section>
        <h2>Traer una copia.</h2>
        <p>Usá el código de la computadora donde la hiciste. Se suma a lo que ya tenés: no borra nada.</p>
        <CodeForm action="Elegir la copia" onSubmit={async (typed) => {
          const added = await api.restoreBackup(typed);
          if (added === null) return "";
          await onRestored();
          return added === 0 ? "Ya tenías todas esas mediciones." : `Listo: sumé ${added} mediciones.`;
        }} />
      </section>
      {bringOld && (
        <section>
          <h2>Traer el historial del comando.</h2>
          <p>Encontré el archivo que guardaba la versión anterior de Libretita. Sumo lo que falte y lo dejo como está.</p>
          <button className="second" onClick={bringOld}>Traer mi historial anterior</button>
        </section>
      )}
    </main>
  );
}
