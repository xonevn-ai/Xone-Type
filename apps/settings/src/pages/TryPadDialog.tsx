import { useEffect, useState } from 'react';
import type { EngineConfigState, RuntimeStatus } from '../bridge/types';
import { Banner } from '../ui/Banner';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';

interface TryPadDialogProps {
  open: boolean;
  config: EngineConfigState;
  status: RuntimeStatus;
  onClose: () => void;
  onTrypadActive?: (active: boolean) => void;
  onOpenEmojiPicker?: () => void;
}

export function TryPadDialog({
  open,
  config,
  status,
  onClose,
  onTrypadActive,
  onOpenEmojiPicker,
}: TryPadDialogProps) {
  const [text, setText] = useState('');

  useEffect(() => {
    onTrypadActive?.(open);
    return () => {
      if (open) onTrypadActive?.(false);
    };
  }, [open, onTrypadActive]);

  const pauseReason = !status.agent_running
    ? 'XONE Type (tiến trình nền) chưa chạy nên ô này chỉ nhận ký tự thô.'
    : !status.accessibility_trusted
      ? 'Chưa có quyền Trợ năng (Accessibility) nên bộ gõ chưa thể chuyển dấu tiếng Việt.'
      : status.external_ime
        ? 'macOS đang chọn bộ gõ khác. Hãy chọn bàn phím ABC để XONE Type hoạt động.'
        : status.secure_input
          ? 'macOS đang bật Nhập liệu bảo mật.'
          : !config.enabled
            ? 'Bộ gõ tiếng Việt đang ở chế độ Tiếng Anh.'
            : null;

  const methodLabel = config.method === 'telex' ? 'Telex' : 'VNI';
  const toneLabel = config.tone_style === 'modern' ? 'dấu mới' : 'dấu cũ';

  return (
    <Dialog open={open} title="Gõ thử tiếng Việt" onClose={onClose}>
      <div className="flex flex-col gap-3">
        {pauseReason && <Banner tone="info" message={pauseReason} />}

        <div className="flex flex-col gap-1.5">
          <label
            htmlFor="try-pad-textarea"
            style={{ fontSize: 'var(--fs-xs)', color: 'var(--fg-secondary)' }}
          >
            Gõ trực tiếp bằng bộ gõ hệ thống đang chạy ({methodLabel}, {toneLabel})
          </label>
          <textarea
            id="try-pad-textarea"
            rows={5}
            value={text}
            onChange={(e) => setText(e.target.value)}
            placeholder="Hãy gõ thử tiếng Việt hoặc :tim tại đây..."
            style={{
              width: '100%',
              fontSize: 'var(--fs-md)',
              color: 'var(--fg-primary)',
              backgroundColor: 'var(--bg-surface)',
              border: '1px solid var(--border-control)',
              borderRadius: 'var(--control-radius)',
              padding: 'var(--space-2) var(--space-3)',
            }}
            className="focus-ring resize-y"
          />
        </div>

        <div className="flex items-center justify-between gap-2 pt-1">
          <div className="flex items-center gap-2">
            <Button onClick={() => setText('')} disabled={text.length === 0}>
              Xoá nội dung
            </Button>
            {onOpenEmojiPicker && (
              <Button onClick={onOpenEmojiPicker}>Chèn emoji…</Button>
            )}
          </div>
          <Button variant="primary" onClick={onClose}>
            Đóng
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
