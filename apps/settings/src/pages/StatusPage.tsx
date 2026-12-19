import { RefreshCw } from 'lucide-react';
import type { EngineConfigState, OsKind, RuntimeStatus, SystemPaneKey } from '../bridge/types';
import { Button } from '../ui/Button';
import { Group } from '../ui/Group';
import { Row } from '../ui/Row';

interface StatusPageProps {
  config: EngineConfigState;
  /** Quyền Trợ năng và Secure Input chỉ có trên macOS. */
  os?: OsKind;
  status: RuntimeStatus;
  onRefresh: () => Promise<void>;
  onReenableAgent: () => Promise<void>;
  onOpenPane: (pane: SystemPaneKey) => Promise<void>;
}

function StatusText({ ok, label }: { ok: boolean; label: string }) {
  return (
    <span
      style={{
        fontSize: 'var(--fs-xs)',
        color: ok ? 'var(--fg-primary)' : 'var(--danger-fg)',
        backgroundColor: ok ? 'var(--bg-subtle)' : 'var(--danger-bg)',
        border: `1px solid ${ok ? 'var(--border-subtle)' : 'var(--danger-border)'}`,
        borderRadius: 'var(--control-radius)',
        padding: '2px var(--space-2)',
      }}
      className="font-medium inline-flex items-center gap-1.5"
    >
      <span
        style={{
          width: 6,
          height: 6,
          backgroundColor: ok ? 'var(--switch-on)' : 'var(--danger-fg)',
        }}
        className="rounded-full inline-block shrink-0"
        aria-hidden="true"
      />
      <span>{label}</span>
    </span>
  );
}

export function StatusPage({
  config,
  os = 'macos',
  status,
  onRefresh,
  onReenableAgent,
  onOpenPane,
}: StatusPageProps) {
  const unknown = <StatusText ok={false} label="Chưa kiểm tra" />;
  const unknownText = 'Cần mở tiến trình nền XONE Type để kiểm tra.';
  const filterActive = status.accessibility_trusted && !status.disabled_by_timeout;

  return (
    <div className="flex flex-col gap-5">
      <div className="flex items-center justify-end">
        <Button onClick={() => void onRefresh()}>
          <RefreshCw className="w-3.5 h-3.5" aria-hidden="true" />
          <span>Làm mới</span>
        </Button>
      </div>

      <Group title="Trạng thái hệ thống">
        <Row
          title="Tiến trình nền XONE Type"
          description={
            status.agent_running
              ? 'Đang chạy trên thanh menu.'
              : 'Chưa chạy. Hãy mở XONE Type trên thanh menu.'
          }
          control={
            <StatusText
              ok={status.agent_running}
              label={status.agent_running ? 'Đang chạy' : 'Chưa chạy'}
            />
          }
        />
        {os === 'macos' && (
          <>
          <Row
            title="Quyền Trợ năng (Accessibility)"
            description={
              !status.agent_running
                ? unknownText
                : status.accessibility_trusted
                  ? 'Đã được cấp quyền nhận và chèn phím.'
                  : 'Chưa có quyền Trợ năng nên bộ gõ chưa thể hoạt động.'
            }
            control={
              !status.agent_running ? (
                unknown
              ) : status.accessibility_trusted ? (
                <StatusText ok label="Đã cấp" />
              ) : (
                <div className="flex items-center gap-2">
                  <StatusText ok={false} label="Thiếu quyền" />
                  <Button variant="primary" onClick={() => void onOpenPane('accessibility')}>
                    Mở Trợ năng
                  </Button>
                </div>
              )
            }
          />
          <Row
            title="Nhập liệu bảo mật (Secure Input)"
            description={
              !status.agent_running
                ? unknownText
                : status.secure_input
                ? 'Một ô mật khẩu hoặc ứng dụng bảo mật đang giữ quyền nhập; XONE Type tự tạm dừng để bảo vệ nội dung của bạn.'
                : 'Không có ứng dụng nào chặn nhập liệu bảo mật.'
            }
            control={
              !status.agent_running ? (
                unknown
              ) : (
                <StatusText
                  ok={!status.secure_input}
                  label={status.secure_input ? 'Đang tạm dừng' : 'Bình thường'}
                />
              )
            }
          />
          </>
        )}
        <Row
          title="Nguồn nhập bàn phím"
          description={
            !status.agent_running
              ? unknownText
              : status.external_ime
              ? os === 'windows'
                ? 'Windows đang dùng bộ gõ khác (Vietnamese Telex hoặc bộ gõ Trung/Nhật/Hàn); XONE Type tạm dừng. Hãy chọn bàn phím ENG để dùng XONE Type.'
                : 'macOS đang dùng bộ gõ khác. Hãy chọn bàn phím ABC để dùng XONE Type.'
              : 'Đang dùng bố cục bàn phím chuẩn.'
          }
          control={
            !status.agent_running ? (
              unknown
            ) : status.external_ime ? (
              <div className="flex items-center gap-2">
                <StatusText ok={false} label="Bộ gõ khác" />
                <Button variant="primary" onClick={() => void onOpenPane('keyboard')}>
                  Mở Bàn phím
                </Button>
              </div>
            ) : (
              <StatusText ok label="Hợp lệ" />
            )
          }
        />
        <Row
          title="Bộ lọc sự kiện bàn phím"
          description={
            !status.agent_running
              ? unknownText
              : status.disabled_by_timeout
                ? 'macOS đã tạm gỡ bộ lọc vì phản hồi quá giờ nhiều lần liên tiếp.'
                : filterActive
                  ? 'Hoạt động ổn định.'
                  : os === 'macos'
                    ? 'Chưa hoạt động vì thiếu quyền Trợ năng.'
                    : 'Chưa hoạt động.'
          }
          control={
            !status.agent_running ? (
              unknown
            ) : status.disabled_by_timeout ? (
              <div className="flex items-center gap-2">
                <StatusText ok={false} label="Tạm tắt" />
                <Button variant="primary" onClick={() => void onReenableAgent()}>
                  Bật lại
                </Button>
              </div>
            ) : (
              <StatusText ok={filterActive} label={filterActive ? 'Ổn định' : 'Chưa hoạt động'} />
            )
          }
        />
        <Row
          title="Khởi động cùng máy"
          description={
            status.autostart_pending_approval
              ? 'macOS đang chờ bạn cho phép XONE Type trong Mục đăng nhập.'
              : config.autostart
                ? 'Đã bật tự khởi động cùng hệ thống.'
                : 'Chưa bật tự khởi động.'
          }
          control={
            status.autostart_pending_approval ? (
              <div className="flex items-center gap-2">
                <StatusText ok={false} label="Chờ duyệt" />
                <Button variant="primary" onClick={() => void onOpenPane('login_items')}>
                  Mở Mục đăng nhập
                </Button>
              </div>
            ) : (
              <StatusText ok label={config.autostart ? 'Đã bật' : 'Đang tắt'} />
            )
          }
        />
      </Group>

      <Group title="Cấu hình">
        <Row
          title="Tệp cấu hình"
          description={
            status.config_warning
              ? status.config_warning
              : status.config_path || 'Đang dùng cấu hình mặc định.'
          }
          control={
            <div className="flex items-center gap-2">
              <StatusText
                ok={!status.config_warning}
                label={status.config_warning ? 'Có cảnh báo' : 'Hợp lệ'}
              />
              {status.config_path && (
                <Button onClick={() => void onOpenPane('config_dir')}>Mở thư mục</Button>
              )}
            </div>
          }
        />
      </Group>
    </div>
  );
}
