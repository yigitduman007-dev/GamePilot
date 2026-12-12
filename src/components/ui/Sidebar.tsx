// GamePilot Sidebar Navigation
import { NavLink } from 'react-router-dom';
import {
  LayoutDashboard,
  Cpu,
  SlidersHorizontal,
  Settings,
  Monitor,
  Gamepad2,
  ClipboardCheck,
} from 'lucide-react';
import { clsx } from 'clsx';

interface NavItem {
  path: string;
  label: string;
  icon: React.ReactNode;
}

const navItems: NavItem[] = [
  { path: '/', label: 'Genel Bakış', icon: <LayoutDashboard className="w-5 h-5" /> },
  { path: '/library', label: 'Oyun kütüphanesi', icon: <Gamepad2 className="w-5 h-5" /> },
  { path: '/monitor', label: 'Oyun izleme', icon: <Monitor className="w-5 h-5" /> },
  { path: '/prepare', label: 'Hazırlık', icon: <ClipboardCheck className="w-5 h-5" /> },
  { path: '/control', label: 'Performans', icon: <SlidersHorizontal className="w-5 h-5" /> },
  { path: '/settings', label: 'Ayarlar', icon: <Settings className="w-5 h-5" /> },
];

export function Sidebar() {
  return (
    <aside className="fixed left-0 top-0 h-full w-64 bg-bg-card border-r border-border flex flex-col z-40">
      <div className="p-6 border-b border-border">
        <div className="flex items-center gap-3">
          <div className="w-10 h-10 rounded-lg bg-accent/20 flex items-center justify-center">
            <Cpu className="w-6 h-6 text-accent" />
          </div>
          <div>
            <h1 className="text-xl font-bold text-text">GamePilot</h1>
            <p className="text-xs text-text-muted">Oyun performansı</p>
          </div>
        </div>
      </div>

      <nav className="flex-1 p-4 space-y-1 overflow-y-auto">
        {navItems.map((item) => (
          <NavLink
            key={item.path}
            to={item.path}
            className={({ isActive }) =>
              clsx(
                'sidebar-link',
                isActive && 'sidebar-link-active'
              )
            }
          >
            {item.icon}
            {item.label}
          </NavLink>
        ))}
      </nav>

      <div className="p-4 border-t border-border">
        <div className="text-xs text-text-muted text-center">
          GamePilot v1.0.0
        </div>
      </div>
    </aside>
  );
}