import { QueryClient, QueryClientProvider } from "@tanstack/react-query";

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 5000,
      refetchOnWindowFocus: true,
    },
  },
});

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <div className="min-h-screen bg-zinc-950 text-zinc-50 flex items-center justify-center">
        <h1 className="text-4xl font-bold tracking-tight">TallowSync</h1>
      </div>
    </QueryClientProvider>
  );
}
