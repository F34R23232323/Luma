import { error } from '@sveltejs/kit';
import { workspaceSections } from '#lib/workspace-routes.ts';
import type { PageLoad } from './$types';

export const load: PageLoad = ({ params }) => {
  if (!workspaceSections.some((section) => section === params.section))
    error(404, 'This workspace page does not exist.');
};
