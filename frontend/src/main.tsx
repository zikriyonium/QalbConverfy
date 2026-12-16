import { FormEvent, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "./style.css";

async function api(path: string, body?: object, method = body ? "POST" : "GET") {
  const res = await fetch("/api" + path, {
    method,
    headers: body ? { "Content-Type": "application/json" } : undefined,
    body: body && JSON.stringify(body),
  });
  if (!res.ok) throw new Error(res.status === 429 ? "Too many tries. Wait a minute." : await res.text());
  return res.status === 204 ? null : res.json();
}

function Auth() {
  const [join, setJoin] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    setBusy(true);
    setError("");
    try {
      await api(join ? "/auth/register" : "/auth/login", Object.fromEntries(new FormData(e.currentTarget)));
      const me = await api("/me");
      location.assign("/" + me.username);
    } catch (err) {
      setError((err as Error).message);
      setBusy(false);
    }
  }
  return (
    <form onSubmit={submit}>
      <input name="email" type="email" placeholder="Email" aria-label="Email" required />
      {join && <input name="username" placeholder="Username" aria-label="Username" required minLength={3} maxLength={20} />}
      <input name="password" type="password" placeholder="Password" aria-label="Password" required minLength={10} />
      {error && <p role="alert">{error}</p>}
      <button disabled={busy}>{join ? "Create account" : "Log in"}</button>
      <button type="button" className="link" onClick={() => setJoin(!join)}>
        {join ? "I already have an account" : "Create a new account"}
      </button>
    </form>
  );
}

function Profile({ name }: { name: string }) {
  const [user, setUser] = useState("");
  const [mine, setMine] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    api("/users/" + encodeURIComponent(name)).then(u => setUser(u.username)).catch(e => setError(e.message));
    api("/me").then(m => setMine(m.username === name.toUpperCase())).catch(() => {});
  }, [name]);
  if (error) return <p role="alert">{error}</p>;
  return (
    <section>
      <h2>{user || "Loading…"}</h2>
      {mine && <button onClick={() => api("/auth/logout", undefined, "POST").then(() => location.assign("/"))}>Log out</button>}
    </section>
  );
}

const name = location.pathname.split("/")[1];
createRoot(document.getElementById("root")!).render(
  <main>
    <a href="/"><h1>QalbConverfy</h1></a>
    {name ? <Profile name={name} /> : <Auth />}
    <footer>Zikriyonium Technology by ZEAIPC</footer>
  </main>
);
