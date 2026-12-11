import { GlobalRegistrator } from '@happy-dom/global-registrator';

GlobalRegistrator.register({ url: 'http://localhost/' });
process.env.VITE_AUTH_MODE ??= 'headers';
