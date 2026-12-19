import type { EngineConfigState } from '../bridge/types';
import { Group } from '../ui/Group';
import { Row } from '../ui/Row';
import { Segmented } from '../ui/Segmented';
import { Switch } from '../ui/Switch';

interface GeneralPageProps {
  config: EngineConfigState;
  osLabel: string;
  onUpdate: (patch: Partial<EngineConfigState>) => void;
}

export function GeneralPage({ config, osLabel, onUpdate }: GeneralPageProps) {
  return (
    <div className="flex flex-col gap-5">
      <Group title="Kiểu gõ & Bỏ dấu">
        <Row
          title="Bật gõ tiếng Việt"
          description="Áp dụng bảng luật âm tiết cho mọi ứng dụng đang nhập"
          control={
            <Switch
              checked={config.enabled}
              onChange={(enabled) => onUpdate({ enabled })}
              label="Bật gõ tiếng Việt"
            />
          }
        />
        <Row
          title="Kiểu gõ"
          description="Chọn quy tắc phím Telex hoặc VNI"
          control={
            <Segmented
              label="Kiểu gõ"
              value={config.method}
              options={[
                { value: 'telex', label: 'Telex' },
                { value: 'vni', label: 'VNI' },
              ]}
              onChange={(method) => onUpdate({ method })}
            />
          }
        />
        <Row
          title="Quy tắc đặt dấu"
          description="Áp dụng cho các vần mở oa, oe, uy"
          control={
            <Segmented
              label="Quy tắc đặt dấu"
              value={config.tone_style}
              options={[
                { value: 'modern', label: 'Mới (hoà)' },
                { value: 'traditional', label: 'Cũ (hòa)' },
              ]}
              onChange={(tone_style) => onUpdate({ tone_style })}
            />
          }
        />
      </Group>

      <Group title="Tối ưu gõ & Hệ thống">
        <Row
          title="Tự giữ từ tiếng Anh"
          description="Trả nguyên phím thô khi ngắt từ nếu khớp từ điển ngoại lệ"
          control={
            <Switch
              checked={config.auto_restore_english}
              onChange={(auto_restore_english) => onUpdate({ auto_restore_english })}
              label="Tự giữ từ tiếng Anh"
            />
          }
        />
        <Row
          title="Tốc ký phụ âm đầu"
          description="Tự đổi f thành ph, j thành gi, w thành qu ở đầu từ"
          control={
            <Switch
              checked={config.quick_consonant_start}
              onChange={(quick_consonant_start) => onUpdate({ quick_consonant_start })}
              label="Tốc ký phụ âm đầu"
            />
          }
        />
        <Row
          title="Tốc ký phụ âm cuối"
          description="Tự đổi g thành ng, h thành nh, k thành ch ở cuối từ"
          control={
            <Switch
              checked={config.quick_consonant_end}
              onChange={(quick_consonant_end) => onUpdate({ quick_consonant_end })}
              label="Tốc ký phụ âm cuối"
            />
          }
        />
        <Row
          title={`Khởi động cùng ${osLabel}`}
          description="Tự mở bộ gõ ở nền khi đăng nhập vào máy"
          control={
            <Switch
              checked={config.autostart}
              onChange={(autostart) => onUpdate({ autostart })}
              label={`Khởi động cùng ${osLabel}`}
            />
          }
        />
      </Group>
    </div>
  );
}
