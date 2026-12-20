import type {
  EngineConfigState,
  OsKind,
  PickerShortcutKind,
  ToggleShortcutKind,
} from '../bridge/types';
import { Group } from '../ui/Group';
import { Row } from '../ui/Row';
import { Segmented } from '../ui/Segmented';
import { Switch } from '../ui/Switch';

interface ShortcutsPageProps {
  config: EngineConfigState;
  /** Hệ điều hành: macOS hiện ký hiệu ⌃⌥⇧, Windows/Ubuntu hiện chữ Ctrl, Alt, Shift. */
  os?: OsKind;
  onUpdate: (patch: Partial<EngineConfigState>) => void;
}

/** Nhãn phím theo hệ điều hành. */
export function shortcutLabels(os: OsKind) {
  const mac = os === 'macos';
  return {
    ctrlShift: mac ? '⌃⇧' : 'Ctrl+Shift',
    ctrlAltE: mac ? '⌃⌥E' : 'Ctrl+Alt+E',
    ctrlShiftE: mac ? '⌃⇧E' : 'Ctrl+Shift+E',
    ctrlShiftWords: mac ? 'Control + Shift (⌃⇧)' : 'Ctrl + Shift',
    trayPlace: mac ? 'biểu tượng thanh menu' : 'biểu tượng ở khay hệ thống',
  };
}

export function ShortcutsPage({ config, os = 'macos', onUpdate }: ShortcutsPageProps) {
  const k = shortcutLabels(os);
  const SHORTCUT_DESCRIPTIONS: Record<ToggleShortcutKind, string> = {
    ctrl_shift: `Nhấn rồi thả tổ hợp ${k.ctrlShiftWords} để chuyển giữa Tiếng Việt và Tiếng Anh.`,
    double_shift: 'Nhấn phím Shift hai lần liên tiếp không kèm phím khác để chuyển chế độ.',
    disabled: `Tạm tắt phím tắt chuyển nhanh; bạn vẫn có thể bật/tắt từ ${k.trayPlace}.`,
  };
  const PICKER_SHORTCUT_DESCRIPTIONS: Record<PickerShortcutKind, string> = {
    ctrl_alt_e: `Mở nhanh bảng chọn emoji và ký hiệu ở bất kỳ ứng dụng nào bằng ${k.ctrlAltE}.`,
    ctrl_shift_e: `Mở nhanh bảng chọn emoji và ký hiệu bằng tổ hợp ${k.ctrlShiftE}.`,
    disabled: `Tắt phím tắt; bạn vẫn có thể mở bảng từ ${k.trayPlace}.`,
  };
  return (
    <div className="flex flex-col gap-5">
      <Group title="Chuyển chế độ gõ">
        <Row
          title="Phím tắt chuyển Anh / Việt"
          description={SHORTCUT_DESCRIPTIONS[config.toggle_shortcut]}
          control={
            <Segmented<ToggleShortcutKind>
              label="Phím tắt chuyển Anh / Việt"
              value={config.toggle_shortcut}
              onChange={(toggle_shortcut) => onUpdate({ toggle_shortcut })}
              options={[
                { value: 'ctrl_shift', label: k.ctrlShift },
                { value: 'double_shift', label: 'Đúp Shift' },
                { value: 'disabled', label: 'Tắt' },
              ]}
            />
          }
        />
      </Group>

      <Group title="Emoji & Ký hiệu">
        <Row
          title="Phím tắt mở bảng chọn"
          description={PICKER_SHORTCUT_DESCRIPTIONS[config.picker_shortcut]}
          control={
            <Segmented<PickerShortcutKind>
              label="Phím tắt mở bảng chọn"
              value={config.picker_shortcut}
              onChange={(picker_shortcut) => onUpdate({ picker_shortcut })}
              options={[
                { value: 'ctrl_alt_e', label: k.ctrlAltE },
                { value: 'ctrl_shift_e', label: k.ctrlShiftE },
                { value: 'disabled', label: 'Tắt' },
              ]}
            />
          }
        />
      </Group>

      <Group title="Hoàn tác nhanh">
        <Row
          htmlFor="toggle-esc-restore"
          title="Esc trả lại chữ gốc"
          description="Nhấn Esc ngay khi đang gõ một từ để lấy lại chính xác các phím đã bấm (luôn tắt trong Terminal và trình soạn mã)."
          control={
            <Switch
              id="toggle-esc-restore"
              checked={config.esc_restore}
              onChange={(esc_restore) => onUpdate({ esc_restore })}
              label="Esc trả lại chữ gốc"
            />
          }
        />
      </Group>
    </div>
  );
}
