package javax.sound.sampled;
public abstract class FloatControl extends Control {
    public static class Type extends Control.Type {
        public static final Type MASTER_GAIN = new Type("Master Gain"), VOLUME = new Type("Volume");
        protected Type(String n) { super(n); }
    }
    public abstract float getValue();
    public abstract void setValue(float v);
    public float getMinimum() { return -80; }
    public float getMaximum() { return 6; }
}
