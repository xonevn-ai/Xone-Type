import { useMemo, useState, type FormEvent } from 'react';
import { Pencil, Plus, Trash2 } from 'lucide-react';
import type { SnippetItem } from '../bridge/types';
import { Banner } from '../ui/Banner';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';
import { EmptyState } from '../ui/EmptyState';
import { Group } from '../ui/Group';
import { Row } from '../ui/Row';
import { Switch } from '../ui/Switch';
import { TextField } from '../ui/TextField';

interface SnippetsPageProps {
  enabled: boolean;
  snippets: SnippetItem[];
  onToggleEnabled: (next: boolean) => void;
  onAdd: (trigger: string, expansion: string) => Promise<void>;
  onUpdate: (id: string, trigger: string, expansion: string) => Promise<void>;
  onToggleItem: (id: string, enabled: boolean) => Promise<void>;
  onRemove: (item: SnippetItem) => Promise<void>;
  onUndoRemove: (item: SnippetItem, index: number) => Promise<void>;
}

export function SnippetsPage({
  enabled,
  snippets,
  onToggleEnabled,
  onAdd,
  onUpdate,
  onToggleItem,
  onRemove,
  onUndoRemove,
}: SnippetsPageProps) {
  const [query, setQuery] = useState('');
  const [dialogOpen, setDialogOpen] = useState(false);
  const [editingItem, setEditingItem] = useState<SnippetItem | null>(null);
  const [trigger, setTrigger] = useState('');
  const [expansion, setExpansion] = useState('');
  const [formError, setFormError] = useState<string | null>(null);
  const [lastDeleted, setLastDeleted] = useState<{ item: SnippetItem; index: number } | null>(null);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return snippets;
    return snippets.filter(
      (s) => s.trigger.toLowerCase().includes(q) || s.expansion.toLowerCase().includes(q),
    );
  }, [snippets, query]);

  const openCreate = () => {
    setEditingItem(null);
    setTrigger('');
    setExpansion('');
    setFormError(null);
    setDialogOpen(true);
  };

  const openEdit = (item: SnippetItem) => {
    setEditingItem(item);
    setTrigger(item.trigger);
    setExpansion(item.expansion);
    setFormError(null);
    setDialogOpen(true);
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setFormError(null);
    try {
      if (editingItem) {
        await onUpdate(editingItem.id, trigger, expansion);
      } else {
        await onAdd(trigger, expansion);
      }
      setDialogOpen(false);
    } catch (err) {
      setFormError(err instanceof Error ? err.message : 'Không thể lưu từ gõ tắt.');
    }
  };

  const handleDelete = async (item: SnippetItem) => {
    const index = snippets.findIndex((s) => s.id === item.id);
    try {
      await onRemove(item);
      setLastDeleted({ item, index: index < 0 ? 0 : index });
    } catch {
      // Lỗi xoá đã hiển thị ở Banner của App, không báo "Đã xoá".
    }
  };

  const handleUndo = async () => {
    if (!lastDeleted) return;
    const { item, index } = lastDeleted;
    try {
      await onUndoRemove(item, index);
      setLastDeleted(null);
    } catch {
      // Giữ lại nút Hoàn tác để người dùng thử lại.
    }
  };

  return (
    <div className="flex flex-col gap-5">
      <Group>
        <Row
          title="Bật gõ tắt"
          description="Tự mở rộng từ viết tắt khi nhấn phím cách hoặc dấu câu"
          control={
            <Switch
              checked={enabled}
              onChange={onToggleEnabled}
              label="Bật gõ tắt"
            />
          }
        />
      </Group>

      {lastDeleted && (
        <Banner
          tone="info"
          message={`Đã xoá từ tắt "${lastDeleted.item.trigger}".`}
          action={
            <Button variant="secondary" onClick={handleUndo}>
              Hoàn tác
            </Button>
          }
        />
      )}

      <div className="flex items-center justify-between gap-3">
        <div className="flex-1 max-w-xs">
          <TextField
            label="Tìm từ gõ tắt"
            hideLabel
            placeholder="Tìm từ tắt hoặc nội dung..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </div>
        <Button variant="primary" onClick={openCreate}>
          <Plus className="w-4 h-4" aria-hidden="true" />
          <span>Thêm từ tắt</span>
        </Button>
      </div>

      {filtered.length === 0 ? (
        <EmptyState
          title={snippets.length === 0 ? 'Chưa có từ gõ tắt nào' : 'Không tìm thấy từ gõ tắt phù hợp'}
          description={
            snippets.length === 0
              ? 'Thêm cặp từ viết tắt để nhập nhanh các cụm từ hoặc địa chỉ thường dùng.'
              : 'Thử từ khoá khác hoặc xoá bộ lọc tìm kiếm hiện tại.'
          }
          action={
            snippets.length === 0 ? (
              <Button variant="primary" onClick={openCreate}>
                Thêm từ tắt đầu tiên
              </Button>
            ) : (
              <Button onClick={() => setQuery('')}>Xoá bộ lọc</Button>
            )
          }
        />
      ) : (
        <Group title={`Danh sách từ gõ tắt (${filtered.length})`}>
          {filtered.map((item) => (
            <Row
              key={item.id}
              title={item.trigger}
              description={item.expansion}
              control={
                <div className="flex items-center gap-2">
                  <Switch
                    checked={item.enabled}
                    onChange={(next) => onToggleItem(item.id, next)}
                    label={`Bật từ tắt ${item.trigger}`}
                  />
                  <Button
                    variant="ghost"
                    aria-label={`Sửa ${item.trigger}`}
                    onClick={() => openEdit(item)}
                  >
                    <Pencil className="w-3.5 h-3.5" aria-hidden="true" />
                  </Button>
                  <Button
                    variant="ghost"
                    aria-label={`Xoá ${item.trigger}`}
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
        open={dialogOpen}
        title={editingItem ? 'Sửa từ gõ tắt' : 'Thêm từ gõ tắt'}
        onClose={() => setDialogOpen(false)}
      >
        <form onSubmit={handleSubmit} className="flex flex-col gap-3">
          {formError && <Banner tone="error" message={formError} />}
          <TextField
            label="Từ tắt"
            placeholder="Ví dụ: xone"
            value={trigger}
            onChange={(e) => setTrigger(e.target.value)}
            required
          />
          <TextField
            label="Nội dung thay thế"
            placeholder="Ví dụ: XONE Media (https://xone.vn)"
            value={expansion}
            onChange={(e) => setExpansion(e.target.value)}
            required
          />
          <div className="flex items-center justify-end gap-2 pt-2">
            <Button onClick={() => setDialogOpen(false)}>Huỷ</Button>
            <Button type="submit" variant="primary">
              {editingItem ? 'Cập nhật' : 'Thêm'}
            </Button>
          </div>
        </form>
      </Dialog>
    </div>
  );
}
