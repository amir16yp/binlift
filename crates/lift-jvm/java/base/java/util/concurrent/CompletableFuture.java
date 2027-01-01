package java.util.concurrent;
import java.util.function.*;
/** What follows runs on the thread that completes, or at once. */
public class CompletableFuture<T> implements Future<T> {
    private boolean done;
    private T value;
    private Throwable failure;
    private final java.util.ArrayList<Runnable> after = new java.util.ArrayList<>();
    public static <U> CompletableFuture<U> completedFuture(U v) { CompletableFuture<U> f = new CompletableFuture<>(); f.complete(v); return f; }
    public static <U> CompletableFuture<U> supplyAsync(Supplier<U> s) {
        CompletableFuture<U> f = new CompletableFuture<>();
        new Thread(() -> { try { f.complete(s.get()); } catch (Throwable t) { f.completeExceptionally(t); } }).start();
        return f;
    }
    public static CompletableFuture<Void> runAsync(Runnable r) { return supplyAsync(() -> { r.run(); return null; }); }
    public synchronized boolean complete(T v) { if (done) return false; value = v; finish(); return true; }
    public synchronized boolean completeExceptionally(Throwable t) { if (done) return false; failure = t; finish(); return true; }
    private void finish() { done = true; notifyAll(); for (Runnable r : after) r.run(); after.clear(); }
    private synchronized void then(Runnable r) { if (done) r.run(); else after.add(r); }
    private <U> CompletableFuture<U> chain(Function<T, U> f) {
        CompletableFuture<U> out = new CompletableFuture<>();
        then(() -> {
            if (failure != null) { out.completeExceptionally(failure); return; }
            try { out.complete(f.apply(value)); } catch (Throwable t) { out.completeExceptionally(t); }
        });
        return out;
    }
    public <U> CompletableFuture<U> thenApply(Function<? super T, ? extends U> f) { return chain(v -> f.apply(v)); }
    public CompletableFuture<Void> thenAccept(Consumer<? super T> f) { return chain(v -> { f.accept(v); return null; }); }
    public CompletableFuture<Void> thenRun(Runnable r) { return chain(v -> { r.run(); return null; }); }
    public synchronized T join() {
        boolean interrupted = false;
        while (!done) try { wait(); } catch (InterruptedException e) { interrupted = true; }
        if (interrupted) Thread.currentThread().interrupt();
        if (failure != null) throw new RuntimeException(failure);
        return value;
    }
    public T get() throws InterruptedException, ExecutionException {
        synchronized (this) { while (!done) wait(); }
        if (failure != null) throw new ExecutionException(failure);
        return value;
    }
    public T get(long time, TimeUnit unit) throws InterruptedException, ExecutionException, TimeoutException {
        long until = System.currentTimeMillis() + unit.toMillis(time);
        synchronized (this) { while (!done && System.currentTimeMillis() < until) wait(Math.max(1, until - System.currentTimeMillis())); }
        if (!done) throw new TimeoutException();
        return get();
    }
    public boolean isDone() { return done; }
    public boolean cancel(boolean i) { return completeExceptionally(new CancellationException()); }
    public boolean isCancelled() { return failure instanceof CancellationException; }
}
