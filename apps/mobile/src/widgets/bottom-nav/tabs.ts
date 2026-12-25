export const tabs = ['home', 'calendar', 'log', 'insights', 'profile'] as const;
export type Tab = (typeof tabs)[number];
