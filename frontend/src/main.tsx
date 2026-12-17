import { FormEvent, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import "./style.css";

async function api(path: string, body?: object, method = body ? "POST" : "GET") {
  const form = body instanceof FormData;
  const res = await fetch("/api" + path, {
    method,
    headers: body && !form ? { "Content-Type": "application/json" } : undefined,
    body: form ? body : body && JSON.stringify(body),
  });
  if (!res.ok) throw new Error(res.status === 429 ? "Too many tries. Wait a minute." : await res.text());
  return res.status === 204 ? null : res.json();
}

type Post = { id: number; user: string; caption: string; likes: number; liked: boolean };
const fail = (e: Error) => alert(e.message);

function Posts({ path, me }: { path: string; me: string }) {
  const [posts, setPosts] = useState<Post[]>();
  const load = () => api(path).then(setPosts).catch(fail);
  useEffect(() => { load(); }, [path]);
  if (!posts) return <p>Loading…</p>;
  if (!posts.length) return <p>No posts yet.</p>;
  return (
    <>
      {posts.map(p => (
        <article key={p.id}>
          <a href={"/" + p.user}><b>{p.user}</b></a>
          <img src={"/api/media/" + p.id} alt={p.caption || "Photo by " + p.user} />
          <p>{p.caption}</p>
          <button onClick={() => api(`/posts/${p.id}/like`, undefined, p.liked ? "DELETE" : "POST").then(load).catch(fail)}>
            {p.liked ? "♥" : "♡"} {p.likes}
          </button>
          {p.user === me && (
            <button className="link" onClick={() => confirm("Delete this post?") && api("/posts/" + p.id, undefined, "DELETE").then(load).catch(fail)}>
              Delete
            </button>
          )}
        </article>
      ))}
    </>
  );
}

function Home({ me }: { me: string }) {
  const [version, setVersion] = useState(0);
  async function share(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const form = e.currentTarget;
    try {
      await api("/posts", new FormData(form));
      form.reset();
      setVersion(v => v + 1);
    } catch (err) { fail(err as Error); }
  }
  return (
    <>
      <nav><a href={"/" + me}>My profile ({me})</a></nav>
      <form onSubmit={share}>
        <input name="caption" placeholder="Caption" aria-label="Caption" maxLength={2000} />
        <input name="photo" type="file" aria-label="Photo" accept="image/jpeg,image/png,image/webp" required />
        <button>Share photo</button>
      </form>
      <Posts key={version} path="/feed" me={me} />
    </>
  );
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
      location.assign("/");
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

function Profile({ name, me }: { name: string; me: string }) {
  const [user, setUser] = useState<{ username: string; following: boolean }>();
  const [error, setError] = useState("");
  const path = "/users/" + encodeURIComponent(name);
  const load = () => api(path).then(setUser).catch(e => setError(e.message));
  useEffect(() => { load(); }, [name]);
  if (error) return <p role="alert">{error}</p>;
  if (!user) return <p>Loading…</p>;
  const leave = () => location.assign("/");
  return (
    <section>
      <h2>{user.username}</h2>
      {me === user.username ? (
        <>
          <button onClick={() => api("/auth/logout", undefined, "POST").then(leave).catch(fail)}>Log out</button>
          <button className="link" onClick={() => confirm("Delete your account and all posts forever?") && api("/me", undefined, "DELETE").then(leave).catch(fail)}>
            Delete account
          </button>
        </>
      ) : me && (
        <button onClick={() => api(path + "/follow", undefined, user.following ? "DELETE" : "POST").then(load).catch(fail)}>
          {user.following ? "Unfollow" : "Follow"}
        </button>
      )}
      {me ? <Posts path={path + "/posts"} me={me} /> : <p><a href="/">Log in to see posts</a></p>}
    </section>
  );
}

function App() {
  const [me, setMe] = useState<string>();
  useEffect(() => { api("/me").then(m => setMe(m.username)).catch(() => setMe("")); }, []);
  const name = location.pathname.split("/")[1];
  return (
    <main>
      <a href="/"><h1>QalbConverfy</h1></a>
      {me === undefined ? <p>Loading…</p> : name ? <Profile name={name} me={me} /> : me ? <Home me={me} /> : <Auth />}
      <footer>Zikriyonium Technology by ZEAIPC</footer>
    </main>
  );
}

createRoot(document.getElementById("root")!).render(<App />);
