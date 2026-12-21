import { QueryClient } from "@tanstack/react-query";

// One client for the app. Query hooks, one place per resource, come with the
// API client in a later change.
export const queryClient = new QueryClient();
