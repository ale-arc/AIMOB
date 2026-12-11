import { describeAimobClientContract } from './contract/describe';
import { createMemoryClient } from './memory-client';

// The same cases run against the `TauriClient` of the packaged app in `bun run test:e2e`.
describeAimobClientContract('MemoryAimobClient', () => createMemoryClient());
