import { EmptyState } from '../ui/EmptyState';

interface PlaceholderPageProps {
  title: string;
}

export function PlaceholderPage({ title }: PlaceholderPageProps) {
  return (
    <EmptyState
      title={`Màn "${title}"`}
      description="Nội dung chi tiết của màn này sẽ được hoàn thiện ở cổng U2."
    />
  );
}
