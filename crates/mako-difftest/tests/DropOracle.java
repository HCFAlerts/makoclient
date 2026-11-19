import java.io.DataOutputStream;
import java.io.IOException;
import java.util.Random;

class DropOracle {
    private static final DataOutputStream OUT = new DataOutputStream(System.out);
    private static final float[] TABLE = new float[65536];

    static {
        for (int i = 0; i < TABLE.length; i++) {
            TABLE[i] = (float) Math.sin(i * Math.PI * 2.0 / TABLE.length);
        }
    }

    public static void main(String[] args) throws IOException {
        switch (args[0]) {
            case "look" -> look();
            case "copies" -> copies();
            case "color" -> color();
            case "flight" -> flights();
            case "grab" -> grab();
            default -> throw new IllegalArgumentException(args[0]);
        }
        OUT.flush();
    }

    private static float sin(float value) {
        return TABLE[(int) (value * 10430.378F) & 65535];
    }

    private static void look() throws IOException {
        float[] hovers = {0.0F, 0.5F, 1.0F, 2.5F, 3.9F, 5.0F, 6.2F, 1.23F};
        for (int i = 0; i < 4096; i++) {
            float age = i * 0.173F;
            float hover = hovers[i % hovers.length];
            float bob = sin(age / 10.0F + hover) * 0.1F + 0.1F;
            float spin = (age / 20.0F + hover) * (180F / (float) Math.PI);
            OUT.writeInt(Float.floatToIntBits(age));
            OUT.writeInt(Float.floatToIntBits(hover));
            OUT.writeInt(Float.floatToIntBits(bob));
            OUT.writeInt(Float.floatToIntBits(spin));
        }
    }

    private static int copyCount(int size) {
        int count = 1;
        if (size > 48) {
            count = 5;
        } else if (size > 32) {
            count = 4;
        } else if (size > 16) {
            count = 3;
        } else if (size > 1) {
            count = 2;
        }
        return count;
    }

    private static void copies() throws IOException {
        for (int size = 0; size <= 64; size++) {
            OUT.writeInt(size);
            OUT.writeInt(copyCount(size));
        }
        for (int copies = 1; copies <= 5; copies++) {
            Random random = new Random(187L);
            for (int copy = 0; copy < 5; copy++) {
                for (int axis = 0; axis < 3; axis++) {
                    float offset = 0.0F;
                    if (copy > 0 && copy < copies) {
                        offset = (random.nextFloat() * 2.0F - 1.0F) * 0.15F;
                    }
                    OUT.writeInt(Float.floatToIntBits(offset));
                }
            }
        }
    }

    private static void color() throws IOException {
        for (int i = 0; i < 2048; i++) {
            float age = i * 0.37F;
            float phase = age / 2.0F;
            int red = (int) ((sin(phase + 0.0F) + 1.0F) * 0.5F * 255.0F);
            int blue = (int) ((sin(phase + 4.1887903F) + 1.0F) * 0.1F * 255.0F);
            OUT.writeInt(Float.floatToIntBits(age));
            OUT.writeInt(red);
            OUT.writeInt(blue);
        }
    }

    private static final int TICKS = 160;

    private static void flights() throws IOException {
        double[][] starts = {
            {1.5, 70.0, 1.5, 800, 1200, -400},
            {0.5, 64.0, 0.5, -8000, 0, 8000},
            {10.25, 80.5, -3.75, 0, -3000, 0},
            {-5.0, 66.0, 5.0, 12000, 6000, -12000},
        };
        double[][] targets = {
            {4.5, 70.8, 1.5},
            {0.5, 64.8, 3.5},
            {10.0, 80.0, -3.0},
            {-5.0, 60.0, 5.5},
            {200.0, 70.0, 200.0},
        };
        for (double[] start : starts) {
            for (double[] target : targets) {
                for (int orb = 0; orb < 2; orb++) {
                    flight(start, target, orb == 1);
                }
            }
        }
    }

    private static void flight(double[] start, double[] target, boolean orb) throws IOException {
        float width = orb ? 0.5F : 0.25F;
        float height = orb ? 0.5F : 0.25F;
        double gravity = orb ? 0.029999999329447746D : 0.03999999910593033D;
        double posX = start[0];
        double posY = start[1];
        double posZ = start[2];
        double motionX = (short) start[3] / 8000.0D;
        double motionY = (short) start[4] / 8000.0D;
        double motionZ = (short) start[5] / 8000.0D;
        float half = width / 2.0F;
        double minX = posX - half;
        double minY = posY;
        double minZ = posZ - half;
        double maxX = posX + half;
        double maxY = posY + height;
        double maxZ = posZ + half;
        OUT.writeByte(orb ? 1 : 0);
        for (int tick = 0; tick < TICKS; tick++) {
            motionY -= gravity;
            if (orb) {
                double range = 8.0D;
                double d1 = (target[0] - posX) / range;
                double d2 = (target[1] - posY) / range;
                double d3 = (target[2] - posZ) / range;
                double d4 = Math.sqrt(d1 * d1 + d2 * d2 + d3 * d3);
                double d5 = 1.0D - d4;
                if (d5 > 0.0D) {
                    d5 *= d5;
                    motionX += d1 / d4 * d5 * 0.1D;
                    motionY += d2 / d4 * d5 * 0.1D;
                    motionZ += d3 / d4 * d5 * 0.1D;
                }
            }
            minX += motionX;
            maxX += motionX;
            minY += motionY;
            maxY += motionY;
            minZ += motionZ;
            maxZ += motionZ;
            posX = (minX + maxX) / 2.0D;
            posY = minY;
            posZ = (minZ + maxZ) / 2.0D;
            float friction = 0.98F;
            motionX *= friction;
            motionY *= 0.9800000190734863D;
            motionZ *= friction;
            OUT.writeLong(Double.doubleToLongBits(posX));
            OUT.writeLong(Double.doubleToLongBits(posY));
            OUT.writeLong(Double.doubleToLongBits(posZ));
            OUT.writeLong(Double.doubleToLongBits(motionX));
            OUT.writeLong(Double.doubleToLongBits(motionY));
            OUT.writeLong(Double.doubleToLongBits(motionZ));
        }
    }

    private static boolean intersects(double[] a, double[] b) {
        return b[3] > a[0] && b[0] < a[3] && b[4] > a[1] && b[1] < a[4] && b[5] > a[2] && b[2] < a[5];
    }

    private static void grab() throws IOException {
        double[] player = {-0.3, 0.0, -0.3, 0.3, 1.8, 0.3};
        double[] reach = {
            player[0] - 1.0, player[1] - 0.5, player[2] - 1.0,
            player[3] + 1.0, player[4] + 0.5, player[5] + 1.0
        };
        for (int orb = 0; orb < 2; orb++) {
            double half = orb == 1 ? 0.25 : 0.125;
            double height = orb == 1 ? 0.5 : 0.25;
            for (int x = -40; x <= 40; x++) {
                for (int y = -16; y <= 40; y++) {
                    for (int z = -40; z <= 40; z += 4) {
                        double px = x * 0.0625;
                        double py = y * 0.0625;
                        double pz = z * 0.0625;
                        double[] item = {px - half, py, pz - half, px + half, py + height, pz + half};
                        OUT.writeByte(orb);
                        OUT.writeByte(x);
                        OUT.writeByte(y);
                        OUT.writeByte(z);
                        OUT.writeByte(intersects(reach, item) ? 1 : 0);
                    }
                }
            }
        }
    }
}
