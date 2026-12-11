import { useCallback, useEffect, useMemo, useState } from "react";
import { Icon } from "./components/icons";
import { MenuBar } from "./components/ui";
import { findScreen, screenHref, screens } from "./screens/registry";

type Theme = "light" | "dark";

type Route = {
  slug: string | null;
  theme: Theme | null;
};

function readHash(): Route {
  const raw = window.location.hash.replace(/^#\/?/, "");
  if (!raw || raw === "gallery") {
    return { slug: null, theme: null };
  }
  const [slug, query] = raw.split("?");
  const themeValue = new URLSearchParams(query ?? "").get("theme");
  return {
    slug: decodeURIComponent(slug),
    theme: themeValue === "light" || themeValue === "dark" ? themeValue : null,
  };
}

function systemTheme(): Theme {
  return window.matchMedia?.("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

export default function App() {
  const [route, setRoute] = useState<Route>(() => readHash());
  const [theme, setTheme] = useState<Theme>(() => readHash().theme ?? systemTheme());

  useEffect(() => {
    const onHashChange = () => {
      const next = readHash();
      setRoute(next);
      if (next.theme) setTheme(next.theme);
    };
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }, []);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  const navigate = useCallback((slug: string | null, nextTheme: Theme = theme) => {
    window.location.hash = slug ? `/${slug}?theme=${nextTheme}` : `/?theme=${nextTheme}`;
  }, [theme]);

  const toggleTheme = useCallback(() => {
    const next: Theme = theme === "light" ? "dark" : "light";
    setTheme(next);
    if (route.slug) {
      window.location.hash = `/${route.slug}?theme=${next}`;
    } else {
      window.location.hash = `/?theme=${next}`;
    }
  }, [route.slug, theme]);

  const screen = findScreen(route.slug);
  const index = screen ? screens.indexOf(screen) : -1;

  return (
    <>
      {screen ? (
        <div className="desktop">
          <MenuBar theme={theme} />
          <screen.Component />
          <ReviewBar
            index={index}
            theme={theme}
            onTheme={toggleTheme}
            onNavigate={navigate}
          />
        </div>
      ) : (
        <Gallery theme={theme} onTheme={toggleTheme} />
      )}
    </>
  );
}

function ReviewBar({
  index,
  theme,
  onTheme,
  onNavigate,
}: {
  index: number;
  theme: Theme;
  onTheme: () => void;
  onNavigate: (slug: string, theme?: Theme) => void;
}) {
  const screen = screens[index];
  const prev = index > 0 ? screens[index - 1] : undefined;
  const next = index >= 0 && index < screens.length - 1 ? screens[index + 1] : undefined;

  return (
    <nav className="review-bar" data-review-bar aria-label="Mockup navigation">
      <a href={`#/?theme=${theme}`}>
        <Icon name="grid" size={13} /> Gallery
      </a>
      <button type="button" disabled={!prev} onClick={() => prev && onNavigate(prev.slug, theme)}>
        <Icon name="chevron-left" size={12} /> Prev
      </button>
      <span className="review-bar__label">
        {screen ? `${screen.number} / ${screens.length}` : "—"}
      </span>
      <button type="button" disabled={!next} onClick={() => next && onNavigate(next.slug, theme)}>
        Next <Icon name="chevron-right" size={12} />
      </button>
      <button type="button" onClick={onTheme} data-testid="toggle-theme">
        <Icon name={theme === "light" ? "moon" : "sun"} size={13} />
        {theme === "light" ? "Dark" : "Light"}
      </button>
    </nav>
  );
}

function Gallery({ theme, onTheme }: { theme: Theme; onTheme: () => void }) {
  const list = useMemo(() => screens, []);

  return (
    <main className="gallery">
      <header className="gallery__header">
        <div className="gallery__eyebrow">Anton-cu · UI mockups</div>
        <h1 className="gallery__title">A local-first desktop control surface</h1>
        <p className="gallery__intro">
          Review mockups for Anton-cu, the clean-room Rust replacement for the original macOS
          computer-use service. Every screen is local-only: no telemetry, no cloud, and nothing
          that reaches beyond this Mac. Screens marked <strong>Proposal</strong> are design
          additions not established by the original UI.
        </p>
        <div style={{ marginTop: 14 }}>
          <button className="btn" type="button" onClick={onTheme}>
            <Icon name={theme === "light" ? "moon" : "sun"} size={14} />
            {theme === "light" ? "Dark theme" : "Light theme"}
          </button>
        </div>
      </header>

      <div className="gallery__grid">
        {list.map((item) => (
          <article className="gallery-card" key={item.slug}>
            <div className="gallery-card__num">{item.number}</div>
            <div className="gallery-card__title">{item.title}</div>
            <p className="gallery-card__desc">{item.description}</p>
            <div className="gallery-card__links">
              <a href={screenHref(item.slug, "light")}>Light</a>
              <a href={screenHref(item.slug, "dark")}>Dark</a>
            </div>
          </article>
        ))}
      </div>
    </main>
  );
}
