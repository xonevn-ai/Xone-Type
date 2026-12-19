import { useState } from 'react';

export function App() {
  const [method, setMethod] = useState<'telex' | 'vni'>('telex');
  const [toneStyle, setToneStyle] = useState<'modern' | 'traditional'>('modern');

  return (
    <main className="min-h-screen flex flex-col items-center justify-center p-6">
      <div className="max-w-xl w-full rounded-2xl border border-emerald-500/20 bg-slate-900/80 p-8 shadow-2xl">
        <div className="flex items-center justify-between mb-6">
          <div>
            <h1 className="text-2xl font-bold tracking-tight text-white">
              XONE <span className="text-emerald-400">Type</span>
            </h1>
            <p className="text-sm text-slate-400">
              Bộ gõ tiếng Việt đa nền tảng (Windows · macOS · Ubuntu Linux)
            </p>
          </div>
          <span className="rounded-full bg-emerald-500/10 px-3 py-1 text-xs font-medium text-emerald-400 border border-emerald-500/20">
            Open Source · MIT
          </span>
        </div>

        <div className="grid grid-cols-2 gap-4 mb-6">
          <button
            onClick={() => setMethod('telex')}
            className={`rounded-xl p-3 text-left border transition ${
              method === 'telex'
                ? 'border-emerald-500 bg-emerald-500/10 text-white'
                : 'border-slate-800 bg-slate-950/50 text-slate-400'
            }`}
          >
            <div className="font-semibold text-sm">Telex</div>
            <div className="text-xs opacity-75">Chuẩn phổ thông nhanh</div>
          </button>

          <button
            onClick={() => setMethod('vni')}
            className={`rounded-xl p-3 text-left border transition ${
              method === 'vni'
                ? 'border-emerald-500 bg-emerald-500/10 text-white'
                : 'border-slate-800 bg-slate-950/50 text-slate-400'
            }`}
          >
            <div className="font-semibold text-sm">VNI</div>
            <div className="text-xs opacity-75">Bỏ dấu bằng phím số 1–9</div>
          </button>
        </div>

        <div className="flex items-center justify-between rounded-xl border border-slate-800 bg-slate-950/60 p-4 mb-6">
          <div>
            <div className="text-sm font-medium text-white">Quy tắc đặt dấu</div>
            <div className="text-xs text-slate-400">
              {toneStyle === 'modern' ? 'Kiểu mới (hoà, thuý)' : 'Kiểu cũ (hòa, thúy)'}
            </div>
          </div>
          <button
            onClick={() => setToneStyle((s) => (s === 'modern' ? 'traditional' : 'modern'))}
            className="rounded-lg bg-slate-800 px-3 py-1.5 text-xs font-medium text-slate-200 hover:bg-slate-700"
          >
            Chuyển kiểu
          </button>
        </div>

        <footer className="text-center text-xs text-slate-500">
          Phát triển &amp; mở nguồn bởi{' '}
          <a href="https://xone.vn" className="text-emerald-400 hover:underline">
            XONE Media (xone.vn)
          </a>
        </footer>
      </div>
    </main>
  );
}

export default App;
