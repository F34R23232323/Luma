export const ssr = true;
import { error } from '@sveltejs/kit';
import { statuses } from '#lib/status.ts';
export const load = ({ params }: { params: { kind: string } }) => {
  const status = statuses[params.kind];
  if (!status) error(404, 'This status page does not exist.');
  error(status.code, status.description);
};
