import type {
  EngineConfigState,
  PickerShortcutKind,
  ToggleShortcutKind,
} from '../bridge/types';
import { Group } from '../ui/Group';
import { Row } from '../ui/Row';
import { Segmented } from '../ui/Segmented';
import { Switch } from '../ui/Switch';

interface ShortcutsPageProps {
  config: EngineConfigState;
  onUpdate: (patch: Partial<EngineConfigState>) => void;
}

const SHORTCUT_DESCRIPTIONS: Record<ToggleShortcutKind, string> = {
  ctrl_shift: 'Nhấn rồi thả tổ hợp Control + Shift (⌃⇧) để chuyển giữa Tiếng Việt và Tiếng Anh.',
  double_shift: 'Nhấn phím Shift hai lần liên tiếp không kèm phím khác để chuyển chế độ.',
  disabled: 'Tạm tắt phím tắt chuyển nhanh; bạn vẫn có thể bật/tắt từ biểu tượng thanh menu.',
};

const PICKER_SHORTCUT_DESCRIPTIONS: Record<PickerShortcutKind, string> = {
  ctrl_alt_e: 'Mở nhanh bảng chọn emoji và ký hiệu ở bất kỳ ứng dụng nào bằng ⌃⌥E.',
  ctrl_shift_e: 'Mở nhanh bảng chọn emoji và ký hiệu bằng tổ hợp ⌃⇧E.',
  disabled: 'Tắt phím tắt; bạn vẫn có thể mở bảng từ biểu tượng thanh menu.',
};

export function ShortcutsPage({ config, onUpdate }: ShortcutsPageProps) {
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
                { value: 'ctrl_shift', label: '⌃⇧' },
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
                { value: 'ctrl_alt_e', label: '⌃⌥E' },
                { value: 'ctrl_shift_e', label: '⌃⇧E' },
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
