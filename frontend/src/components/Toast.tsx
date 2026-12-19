import { createContext, useCallback, useContext, useState } from 'react';
import { AlertCircle, CheckCircle2 } from 'lucide-react';

interface ToastItem {
  id: number;
  message: string;
  kind: 'info' | 'error';
}

interface ToastCtx {
  notify: (message: string, kind?: 'info' | 'error') => void;
}

const Context = createContext<ToastCtx>({ notify: () => {} });

export function ToastProvider({ children }: { children: React.ReactNode }) {
  const [items, setItems] = useState<ToastItem[]>([]);

  const notify = useCallback((message: string, kind: 'info' | 'error' = 'info') => {
    const id = Date.now() + Math.floor(Math.random() * 1000);
    setItems((prev) => [...prev, { id, message, kind }]);
    window.setTimeout(() => {
      setItems((prev) => prev.filter((i) => i.id !== id));
    }, 4500);
  }, []);

  return (
    <Context.Provider value={{ notify }}>
      {children}
      <div className="cb-toast-container no-print" role="status" aria-live="polite">
        {items.map((t) => (
          <div key={t.id} className={`cb-toast ${t.kind === 'error' ? 'error' : ''}`} style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            {t.kind === 'error' ? <AlertCircle size={15} style={{ flexShrink: 0 }} /> : <CheckCircle2 size={15} style={{ flexShrink: 0 }} />}
            <span>{t.message}</span>
          </div>
        ))}
      </div>
    </Context.Provider>
  );
}

export function useToast() {
  return useContext(Context);
}
