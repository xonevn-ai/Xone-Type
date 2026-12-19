import { useEffect, useMemo, useState, type FormEvent } from 'react';
import { Pencil, Plus, Trash2 } from 'lucide-react';
import type { WordExceptionItem, WordWinner } from '../bridge/types';
import { Banner } from '../ui/Banner';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';
import { EmptyState } from '../ui/EmptyState';
import { Group } from '../ui/Group';
import { Row } from '../ui/Row';
import { Segmented } from '../ui/Segmented';
import { Switch } from '../ui/Switch';
import { TextField } from '../ui/TextField';

interface ExceptionsPageProps {
  exceptions: WordExceptionItem[];
  onAdd: (word: string, winner: WordWinner) => Promise<void>;
  onUpdate: (id: string, word: string, winner: WordWinner) => Promise<void>;
  onToggleItem: (id: string, enabled: boolean) => Promise<void>;
  onRemove: (item: WordExceptionItem) => Promise<void>;
  onUndoRemove: (item: WordExceptionItem, index: number) => Promise<void>;
  onRawEntry: (active: boolean) => void;
}

const WINNER_LABELS: Record<WordWinner, string> = {
  english: 'Luôn giữ nguyên tiếng Anh khi kết thúc từ',
  vietnamese: 'Ưu tiên biến đổi thành tiếng Việt khi kết thúc từ',
};

export function ExceptionsPage({
  exceptions,
  onAdd,
  onUpdate,
  onToggleItem,
  onRemove,
  onUndoRemove,
  onRawEntry,
}: ExceptionsPageProps) {
  const [query, setQuery] = useState('');
  const [dialogOpen, setDialogOpen] = useState(false);
  const [editingItem, setEditingItem] = useState<WordExceptionItem | null>(null);
  const [word, setWord] = useState('');
  const [winner, setWinner] = useState<WordWinner>('english');
  const [formError, setFormError] = useState<string | null>(null);
  const [lastDeleted, setLastDeleted] = useState<{ item: WordExceptionItem; index: number } | null>(
    null,
  );

  // Không tạm ngừng bỏ dấu thì gõ "rust" vào ô này sẽ thành "rút".
  useEffect(() => {
    if (!dialogOpen) return;
    onRawEntry(true);
    return () => onRawEntry(false);
  }, [dialogOpen, onRawEntry]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return exceptions;
    return exceptions.filter((item) => item.word.toLowerCase().includes(q));
  }, [exceptions, query]);

  const openCreate = () => {
    setEditingItem(null);
    setWord('');
    setWinner('english');
    setFormError(null);
    setDialogOpen(true);
  };

  const openEdit = (item: WordExceptionItem) => {
    setEditingItem(item);
    setWord(item.word);
    setWinner(item.winner);
    setFormError(null);
    setDialogOpen(true);
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setFormError(null);
    try {
      if (editingItem) {
        await onUpdate(editingItem.id, word, winner);
      } else {
        await onAdd(word, winner);
      }
      setDialogOpen(false);
    } catch (err) {
      setFormError(err instanceof Error ? err.message : 'Không thể lưu từ ngoại lệ.');
    }
  };

  const handleDelete = async (item: WordExceptionItem) => {
    const index = exceptions.findIndex((e) => e.id === item.id);
    try {
      await onRemove(item);
      setLastDeleted({ item, index: index < 0 ? 0 : index });
    } catch {
      // Lỗi đã hiển thị ở Banner của App.
    }
  };

  const handleUndo = async () => {
    if (!lastDeleted) return;
    const { item, index } = lastDeleted;
    try {
      await onUndoRemove(item, index);
      setLastDeleted(null);
    } catch {
      // Giữ lại Banner Hoàn tác để người dùng thử lại.
    }
  };

  return (
    <div className="flex flex-col gap-5">
      {lastDeleted && (
        <Banner
          tone="info"
          message={`Đã xoá ngoại lệ "${lastDeleted.item.word}".`}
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
            label="Tìm từ ngoại lệ"
            hideLabel
            placeholder="Tìm từ ngoại lệ..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </div>
        <Button variant="primary" onClick={openCreate}>
          <Plus className="w-4 h-4" aria-hidden="true" />
          <span>Thêm ngoại lệ</span>
        </Button>
      </div>

      {filtered.length === 0 ? (
        <EmptyState
          title={
            exceptions.length === 0
              ? 'Chưa có từ ngoại lệ nào'
              : 'Không tìm thấy từ ngoại lệ phù hợp'
          }
          description={
            exceptions.length === 0
              ? 'Thêm các từ riêng hoặc thuật ngữ bạn muốn cố định cách xử lý khi kết thúc từ.'
              : 'Thử từ khoá khác hoặc xoá bộ lọc tìm kiếm hiện tại.'
          }
          action={
            exceptions.length === 0 ? (
              <Button variant="primary" onClick={openCreate}>
                Thêm ngoại lệ đầu tiên
              </Button>
            ) : (
              <Button onClick={() => setQuery('')}>Xoá bộ lọc</Button>
            )
          }
        />
      ) : (
        <Group title={`Danh sách từ ngoại lệ (${filtered.length})`}>
          {filtered.map((item) => (
            <Row
              key={item.id}
              title={item.word}
              description={WINNER_LABELS[item.winner]}
              control={
                <div className="flex items-center gap-2">
                  <Switch
                    checked={item.enabled}
                    onChange={(next) => onToggleItem(item.id, next)}
                    label={`Bật ngoại lệ ${item.word}`}
                  />
                  <Button
                    variant="ghost"
                    aria-label={`Sửa ${item.word}`}
                    onClick={() => openEdit(item)}
                  >
                    <Pencil className="w-3.5 h-3.5" aria-hidden="true" />
                  </Button>
                  <Button
                    variant="ghost"
                    aria-label={`Xoá ${item.word}`}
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
        title={editingItem ? 'Sửa từ ngoại lệ' : 'Thêm từ ngoại lệ'}
        onClose={() => setDialogOpen(false)}
      >
        <form onSubmit={handleSubmit} className="flex flex-col gap-4">
          {formError && <Banner tone="error" message={formError} />}
          <TextField
            label="Từ cần cố định (một từ, không khoảng trắng)"
            placeholder="Ví dụ: rust hoặc more"
            value={word}
            onChange={(e) => setWord(e.target.value)}
            autoCapitalize="none"
            autoCorrect="off"
            spellCheck={false}
            required
          />
          <p style={{ fontSize: 'var(--fs-xs)', color: 'var(--fg-secondary)' }} className="m-0">
            Gõ đúng các phím bạn bấm. XONE Type tạm ngừng bỏ dấu khi hộp này đang mở.
          </p>
          <div className="flex flex-col gap-1.5">
            <span style={{ fontSize: 'var(--fs-xs)', color: 'var(--fg-secondary)' }}>
              Kết quả khi kết thúc từ
            </span>
            <Segmented<WordWinner>
              label="Kết quả khi kết thúc từ"
              value={winner}
              onChange={setWinner}
              options={[
                { value: 'english', label: 'Giữ tiếng Anh' },
                { value: 'vietnamese', label: 'Ra tiếng Việt' },
              ]}
            />
          </div>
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
