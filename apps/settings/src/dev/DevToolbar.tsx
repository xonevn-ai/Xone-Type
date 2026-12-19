import type { OsKind, ThemeMode } from '../bridge/types';
import { Button } from '../ui/Button';
import { Segmented } from '../ui/Segmented';

interface DevToolbarProps {
  os: OsKind;
  theme: ThemeMode;
  onChangeOs: (os: OsKind) => void;
  onChangeTheme: (theme: ThemeMode) => void;
  onSimulateLoadError: () => void;
  onToggleWriteError: () => void;
  writeErrorEnabled: boolean;
}

export function DevToolbar({
  os,
  theme,
  onChangeOs,
  onChangeTheme,
  onSimulateLoadError,
  onToggleWriteError,
  writeErrorEnabled,
}: DevToolbarProps) {
  return (
    <div
      aria-label="Thanh thử nghiệm phát triển"
      style={{
        backgroundColor: 'var(--bg-surface)',
        borderBottom: '1px solid var(--border-subtle)',
        padding: 'var(--space-2) var(--space-4)',
      }}
      className="w-full flex flex-wrap items-center justify-between gap-3"
    >
      <div className="flex items-center gap-3">
        <Segmented
          label="Chọn hệ điều hành thử nghiệm"
          value={os}
          options={[
            { value: 'macos', label: 'macOS' },
            { value: 'windows', label: 'Windows' },
            { value: 'ubuntu', label: 'Ubuntu' },
          ]}
          onChange={onChangeOs}
        />
        <Segmented
          label="Chọn chế độ sáng tối"
          value={theme}
          options={[
            { value: 'light', label: 'Sáng' },
            { value: 'dark', label: 'Tối' },
          ]}
          onChange={onChangeTheme}
        />
      </div>

      <div className="flex items-center gap-2">
        <Button onClick={onSimulateLoadError}>Giả lập lỗi tải</Button>
        <Button
          variant={writeErrorEnabled ? 'danger' : 'secondary'}
          onClick={onToggleWriteError}
        >
          {writeErrorEnabled ? 'Đang bật lỗi ghi' : 'Giả lập lỗi ghi'}
        </Button>
      </div>
    </div>
  );
}
