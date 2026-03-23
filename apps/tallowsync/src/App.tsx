import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Button } from "@/components/ui/button";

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
      <div className="min-h-screen bg-background text-foreground flex items-center justify-center">
        <Card className="w-[400px]">
          <CardHeader>
            <CardTitle className="text-2xl">TallowSync</CardTitle>
            <CardDescription>
              Desktop file sync powered by the Tallow engine
            </CardDescription>
          </CardHeader>
          <CardContent className="flex gap-2">
            <Button variant="default">Get Started</Button>
            <Button variant="outline">Settings</Button>
          </CardContent>
        </Card>
      </div>
    </QueryClientProvider>
  );
}
