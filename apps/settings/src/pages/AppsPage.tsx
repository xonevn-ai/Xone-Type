import { useMemo, useState } from 'react';
import { AppWindow, Trash2 } from 'lucide-react';
import type { AppStateItem } from '../bridge/types';
import { Banner } from '../ui/Banner';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';
import { EmptyState } from '../ui/EmptyState';
import { Group } from '../ui/Group';
import { Row } from '../ui/Row';
import { Segmented } from '../ui/Segmented';
import { Switch } from '../ui/Switch';
import { TextField } from '../ui/TextField';

interface AppsPageProps {
  rememberAppState: boolean;
  apps: AppStateItem[];
  onToggleRemember: (next: boolean) => void;
  onSetAppEnabled: (appId: string, enabled: boolean) => Promise<void>;
  onRemoveApp: (item: AppStateItem) => Promise<void>;
  onUndoRemoveApp: (item: AppStateItem, index: number) => Promise<void>;
  onClearApps: () => Promise<void>;
}

export function AppsPage({
  rememberAppState,
  apps,
  onToggleRemember,
  onSetAppEnabled,
  onRemoveApp,
  onUndoRemoveApp,
  onClearApps,
}: AppsPageProps) {
  const [query, setQuery] = useState('');
  const [confirmClearOpen, setConfirmClearOpen] = useState(false);
  const [lastDeleted, setLastDeleted] = useState<{ item: AppStateItem; index: number } | null>(
    null,
  );

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return apps;
    return apps.filter(
      (a) =>
        a.app_name.toLowerCase().includes(q) || a.app_id.toLowerCase().includes(q),
    );
  }, [apps, query]);

  const handleDelete = async (item: AppStateItem) => {
    const index = apps.findIndex((a) => a.app_id === item.app_id);
    try {
      await onRemoveApp(item);
      setLastDeleted({ item, index: index < 0 ? 0 : index });
    } catch {
      // Lỗi đã hiển thị ở Banner của App.
    }
  };

  const handleUndo = async () => {
    if (!lastDeleted) return;
    const { item, index } = lastDeleted;
    try {
      await onUndoRemoveApp(item, index);
      setLastDeleted(null);
    } catch {
      // Giữ lại nút Hoàn tác để người dùng thử lại.
    }
  };

  const handleClearAll = async () => {
    try {
      await onClearApps();
      setLastDeleted(null);
      setConfirmClearOpen(false);
    } catch {
      setConfirmClearOpen(false);
    }
  };

  return (
    <div className="flex flex-col gap-5">
      <Group>
        <Row
          htmlFor="toggle-remember-apps"
          title="Nhớ Anh / Việt theo ứng dụng"
          description="Khi bật, mỗi ứng dụng giữ chế độ bạn đã chọn trong đó. Ứng dụng chưa chọn dùng chế độ ở trang Chung."
          control={
            <Switch
              id="toggle-remember-apps"
              checked={rememberAppState}
              onChange={onToggleRemember}
              label="Nhớ Anh / Việt theo ứng dụng"
            />
          }
        />
      </Group>

      {lastDeleted && (
        <Banner
          tone="info"
          message={`Đã xoá "${lastDeleted.item.app_name}" khỏi danh sách ghi nhớ.`}
          action={
            <Button variant="secondary" onClick={handleUndo}>
              Hoàn tác
            </Button>
          }
        />
      )}

      {apps.length > 0 && (
        <div className="flex items-center justify-between gap-3">
          <div className="flex-1 max-w-xs">
            <TextField
              label="Tìm ứng dụng đã nhớ"
              hideLabel
              placeholder="Tìm tên hoặc mã ứng dụng..."
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>
          <Button variant="danger" onClick={() => setConfirmClearOpen(true)}>
            Xoá tất cả
          </Button>
        </div>
      )}

      {filtered.length === 0 ? (
        <EmptyState
          title={
            apps.length === 0
              ? 'Chưa có ứng dụng nào được ghi nhớ'
              : 'Không tìm thấy ứng dụng phù hợp'
          }
          description={
            apps.length === 0
              ? 'Khi tuỳ chọn trên đang bật và bạn chuyển chế độ Anh/Việt trong một ứng dụng, XONE Type sẽ ghi nhận ở đây.'
              : 'Thử từ khoá khác hoặc xoá bộ lọc tìm kiếm hiện tại.'
          }
          action={
            apps.length > 0 ? (
              <Button onClick={() => setQuery('')}>Xoá bộ lọc</Button>
            ) : undefined
          }
        />
      ) : (
        <Group title={`Ứng dụng đã nhớ (${filtered.length})`}>
          {filtered.map((item) => (
            <Row
              key={item.app_id}
              title={item.app_name}
              description={item.app_id}
              leading={
                item.icon_data_url ? (
                  <img
                    src={item.icon_data_url}
                    alt=""
                    className="w-6 h-6 rounded object-contain shrink-0"
                  />
                ) : (
                  <span
                    style={{
                      backgroundColor: 'var(--bg-subtle)',
                      color: 'var(--fg-secondary)',
                      borderRadius: 'var(--control-radius)',
                    }}
                    className="w-6 h-6 inline-flex items-center justify-center shrink-0"
                    aria-hidden="true"
                  >
                    <AppWindow className="w-4 h-4" />
                  </span>
                )
              }
              control={
                <div className="flex items-center gap-2">
                  <Segmented<'vi' | 'en'>
                    label={`Chế độ gõ cho ${item.app_name}`}
                    value={item.enabled ? 'vi' : 'en'}
                    onChange={(next) => onSetAppEnabled(item.app_id, next === 'vi')}
                    options={[
                      { value: 'vi', label: 'Việt' },
                      { value: 'en', label: 'Anh' },
                    ]}
                  />
                  <Button
                    variant="ghost"
                    aria-label={`Xoá ${item.app_name}`}
                    onClick={() => handleDelete(item)}
                  >
                    <Trash2 className="w-3.5 h-3.5" aria-hidden="true" />
                  </Button>
                </div>
              }
            />
          ))}
        </Group>
      )}

      <Dialog
        open={confirmClearOpen}
        title="Xoá tất cả ứng dụng đã nhớ?"
        onClose={() => setConfirmClearOpen(false)}
      >
        <div className="flex flex-col gap-4">
          <p style={{ fontSize: 'var(--fs-sm)', color: 'var(--fg-secondary)' }} className="m-0">
            Thao tác này sẽ xoá toàn bộ trạng thái Anh/Việt đã lưu cho từng ứng dụng.
          </p>
          <div className="flex items-center justify-end gap-2">
            <Button onClick={() => setConfirmClearOpen(false)}>Huỷ</Button>
            <Button variant="danger" onClick={handleClearAll}>
              Xoá tất cả
            </Button>
          </div>
        </div>
      </Dialog>
    </div>
  );
}
