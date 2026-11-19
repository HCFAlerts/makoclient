import java.io.DataOutputStream;
import java.io.IOException;

class MathOracle {
    private static final DataOutputStream OUT = new DataOutputStream(System.out);

    public static void main(String[] args) throws IOException {
        switch (args[0]) {
            case "trig" -> trig();
            case "sqrt" -> roots();
            case "floor" -> floors();
            case "skylight" -> skylight();
            default -> throw new IllegalArgumentException(args[0]);
        }
        OUT.flush();
    }

    private static void trig() throws IOException {
        float[] table = new float[65536];
        for (int i = 0; i < table.length; i++) {
            table[i] = (float) Math.sin(i * Math.PI * 2.0 / table.length);
        }
        for (int i = 0; i < table.length; i++) {
            float angle = (i + 0.5f) / 10430.378f;
            trigCase(table, angle);
            trigCase(table, -angle);
        }
        for (float value : new float[] {
                0.0f, -0.0f, Float.MIN_VALUE, -Float.MIN_VALUE,
                Float.MAX_VALUE, -Float.MAX_VALUE, Float.POSITIVE_INFINITY,
                Float.NEGATIVE_INFINITY, Float.NaN
        }) {
            trigCase(table, value);
        }
    }

    private static void skylight() throws IOException {
        float[] table = new float[65536];
        for (int i = 0; i < table.length; i++) {
            table[i] = (float) Math.sin(i * Math.PI * 2.0 / table.length);
        }
        for (long time = 0; time < 48000; time++) {
            int i = (int) (time % 24000L);
            float f = ((float) i + 1.0f) / 24000.0f - 0.25f;
            if (f < 0.0f) {
                f += 1.0f;
            }
            if (f > 1.0f) {
                f -= 1.0f;
            }
            float f1 = f;
            f = 1.0f - (float) ((Math.cos((double) f * Math.PI) + 1.0D) / 2.0D);
            f = f1 + (f - f1) / 3.0f;
            float cos = table[(int) (f * (float) Math.PI * 2.0f * 10430.378f + 16384.0f) & 65535];
            float g = 1.0f - (cos * 2.0f + 0.5f);
            g = Math.max(0.0f, Math.min(1.0f, g));
            g = 1.0f - g;
            g = 1.0f - g;
            OUT.writeLong(time);
            OUT.writeInt((int) (g * 11.0f));
        }
    }

    private static void trigCase(float[] table, float angle) throws IOException {
        OUT.writeInt(Float.floatToIntBits(angle));
        OUT.writeInt(Float.floatToIntBits(table[(int) (angle * 10430.378f) & 65535]));
        OUT.writeInt(Float.floatToIntBits(table[(int) (angle * 10430.378f + 16384.0f) & 65535]));
    }

    private static void roots() throws IOException {
        for (float value : new float[] {
                0.0f, -0.0f, Float.MIN_VALUE, Float.MIN_NORMAL, Float.MAX_VALUE,
                2.0f, 4.0f, Float.POSITIVE_INFINITY, Float.NaN
        }) {
            rootCase(value);
        }
        int bits = 0x12345678;
        for (int i = 0; i < 8192; i++) {
            bits = bits * 1664525 + 1013904223;
            rootCase(Float.intBitsToFloat(bits & 0x7fffffff));
        }
    }

    private static void rootCase(float value) throws IOException {
        OUT.writeInt(Float.floatToIntBits(value));
        OUT.writeInt(Float.floatToIntBits((float) Math.sqrt((double) value)));
    }

    private static void floors() throws IOException {
        for (double value : new double[] {
                0.0, -0.0, Double.MIN_VALUE, -Double.MIN_VALUE,
                0.5, -0.5, 1.0, -1.0, 1.999, -1.999,
                Integer.MIN_VALUE, Math.nextDown((double) Integer.MIN_VALUE),
                Math.nextUp((double) Integer.MIN_VALUE), Integer.MAX_VALUE,
                Math.nextDown((double) Integer.MAX_VALUE),
                Math.nextUp((double) Integer.MAX_VALUE),
                -Double.MAX_VALUE, Double.MAX_VALUE,
                Double.NEGATIVE_INFINITY, Double.POSITIVE_INFINITY, Double.NaN
        }) {
            floorCase(value);
        }
        for (int i = -4096; i <= 4096; i++) {
            floorCase(i * 0.25);
        }
    }

    private static void floorCase(double value) throws IOException {
        int truncated = (int) value;
        OUT.writeLong(Double.doubleToLongBits(value));
        OUT.writeInt(value < truncated ? truncated - 1 : truncated);
    }
}
