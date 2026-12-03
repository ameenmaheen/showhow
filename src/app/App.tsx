import { Home } from '../features/home/Home';

export function App() {
  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="wordmark">ShowHow</div>
        <nav aria-label="Main navigation">
          <a href="#home" aria-current="page">Home</a>
        </nav>
      </aside>
      <Home />
    </div>
  );
}
