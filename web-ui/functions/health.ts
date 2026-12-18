import type { PagesFunction } from './env';

export const onRequestGet: PagesFunction = async () => {
  return Response.json({ status: 'ok', service: 'opyfa-sync-d1' });
};
