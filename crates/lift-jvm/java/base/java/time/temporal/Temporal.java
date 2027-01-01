package java.time.temporal;
public interface Temporal extends TemporalAccessor {
    Temporal plus(long amount, TemporalUnit unit);
    long until(Temporal end, TemporalUnit unit);
}
