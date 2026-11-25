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
            case "atan2" -> atans();
            case "mouse" -> mouse();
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

    private static void mouse() throws IOException {
        float[] sensitivities = {0.0F, 0.25F, 0.5F, 0.75F, 1.0F, 0.3333F, 0.85F};
        int[] counts = {0, 1, -1, 3, -7, 16, -60, 127, 500, -2048, 8001};
        float[][] starts = {{0.0F, 0.0F}, {12.5F, -4.0F}, {-179.9F, 89.5F}, {359.9F, -89.9F}};
        for (float sensitivity : sensitivities) {
            for (boolean invert : new boolean[] {false, true}) {
                for (int dx : counts) {
                    for (int dy : counts) {
                        for (float[] start : starts) {
                            mouseCase(sensitivity, invert, dx, dy, start[0], start[1]);
                        }
                    }
                }
            }
        }
    }

    private static void mouseCase(
            float sensitivity, boolean invert, int dx, int dy, float yaw, float pitch)
            throws IOException {
        float base = sensitivity * 0.6F + 0.2F;
        float scale = base * base * base * 8.0F;
        float yawDelta = (float) dx * scale;
        float pitchDelta = (float) dy * scale * (float) (invert ? -1 : 1);
        float newYaw = (float) ((double) yaw + (double) yawDelta * 0.15D);
        float newPitch = (float) ((double) pitch - (double) pitchDelta * 0.15D);
        if (newPitch < -90.0F) {
            newPitch = -90.0F;
        }
        if (newPitch > 90.0F) {
            newPitch = 90.0F;
        }
        OUT.writeInt(Float.floatToIntBits(sensitivity));
        OUT.writeByte(invert ? 1 : 0);
        OUT.writeInt(dx);
        OUT.writeInt(dy);
        OUT.writeInt(Float.floatToIntBits(yaw));
        OUT.writeInt(Float.floatToIntBits(pitch));
        OUT.writeInt(Float.floatToIntBits(newYaw));
        OUT.writeInt(Float.floatToIntBits(newPitch));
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

    private static final double[] ASIN = new double[257];
    private static final double[] COS = new double[257];

    private static void atans() throws IOException {
        for (int i = 0; i < 257; i++) {
            ASIN[i] = StrictMath.asin(i / 256.0);
            COS[i] = StrictMath.cos(ASIN[i]);
        }
        double[] special = {0.0, -0.0, 1.0, -1.0, 0.5, -2.0, 1.0e-9, -3.0e-12, 7.25};
        for (double y : special) {
            for (double x : special) {
                atanCase(y, x);
            }
        }
        long state = 0x2545F4914F6CDD1DL;
        for (int i = 0; i < 8192; i++) {
            state = state * 6364136223846793005L + 1442695040888963407L;
            double y = ((state >>> 11) * 0x1.0p-53 - 0.5) * 4.0;
            state = state * 6364136223846793005L + 1442695040888963407L;
            double x = ((state >>> 11) * 0x1.0p-53 - 0.5) * 4.0;
            atanCase(y, x);
        }
    }

    private static void atanCase(double y, double x) throws IOException {
        OUT.writeLong(Double.doubleToRawLongBits(y));
        OUT.writeLong(Double.doubleToRawLongBits(x));
        OUT.writeLong(Double.doubleToRawLongBits(fastAtan2(y, x)));
    }

    private static double fastAtan2(double y, double x) {
        double length = x * x + y * y;
        if (Double.isNaN(length)) {
            return Double.NaN;
        }
        boolean negativeY = y < 0.0;
        if (negativeY) {
            y = -y;
        }
        boolean negativeX = x < 0.0;
        if (negativeX) {
            x = -x;
        }
        boolean swap = y > x;
        if (swap) {
            double t = x;
            x = y;
            y = t;
        }
        double half = 0.5 * length;
        double guess = Double.longBitsToDouble(6910469410427058090L - (Double.doubleToRawLongBits(length) >> 1));
        double scale = guess * (1.5 - half * guess * guess);
        x *= scale;
        y *= scale;
        double bias = 17592186044416.0;
        double biased = bias + y;
        int index = (int) Double.doubleToRawLongBits(biased);
        double step = biased - bias;
        double rest = y * COS[index] - x * step;
        double angle = ASIN[index] + (6.0 + rest * rest) * rest * 0.16666666666666666;
        if (swap) {
            angle = Math.PI / 2.0 - angle;
        }
        if (negativeX) {
            angle = Math.PI - angle;
        }
        if (negativeY) {
            angle = -angle;
        }
        return angle;
    }

    private static void floorCase(double value) throws IOException {
        int truncated = (int) value;
        OUT.writeLong(Double.doubleToLongBits(value));
        OUT.writeInt(value < truncated ? truncated - 1 : truncated);
    }
}
