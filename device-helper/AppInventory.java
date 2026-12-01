package fkatool;

import android.content.pm.ApplicationInfo;
import android.content.pm.IPackageManager;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.drawable.BitmapDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.DrawableContainer;
import android.os.ServiceManager;
import android.util.Base64;

import java.io.BufferedReader;
import java.io.File;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.lang.reflect.Method;
import java.util.List;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

public final class AppInventory {
    private AppInventory() { }

    public static void main(String[] args) {
        PrintStream out = new PrintStream(System.out);
        IPackageManager pm = null;
        String mode = args.length > 0 ? args[0] : "self-test";
        String[] rest = new String[Math.max(0, args.length - 2)];
        if (args.length > 2) System.arraycopy(args, 2, rest, 0, rest.length);
        int exit = 0;
        try {
            pm = IPackageManager.Stub.asInterface(ServiceManager.getService("package"));
            if (mode.equals("list")) {
                writeAppList(out, pm);
                return;
            }
            if (mode.equals("icon")) {
                if (args.length < 3) throw new IllegalArgumentException("usage: icon <user> <package...>");
                writeIcons(out, pm, rest);
                return;
            }
            if (mode.equals("self-test")) {
                selfTest(out, pm);
                return;
            }
            throw new IllegalArgumentException("unknown mode");
        } catch (Throwable error) {
            exit = 1;
            error.printStackTrace(System.err);
        } finally {
            out.flush();
            System.out.flush();
            System.err.flush();
            closeQuietly(out);
            if (pm != null) closeQuietly(pm.asBinder());
            Runtime.getRuntime().halt(exit);
        }
    }

    private static void writeAppList(PrintStream out, IPackageManager pm) throws Exception {
        List<ApplicationInfo> apps = pm.getInstalledApplications(0, null, 0);
        for (ApplicationInfo info : apps) {
            out.println(info.packageName);
        }
        out.flush();
    }

    private static void writeIcons(PrintStream out, IPackageManager pm, String[] packages) throws Exception {
        for (String pkg : packages) {
            try {
                if (!pkg.matches("[A-Za-z0-9._]+")) throw new IllegalArgumentException("invalid package");
                Drawable drawable = pm.getApplicationIcon(pkg);
                if (drawable == null) throw new IllegalStateException("missing icon");
                if (drawable instanceof DrawableContainer) {
                    drawable = ((DrawableContainer) drawable).getCurrent();
                    if (drawable == null) throw new IllegalStateException("missing icon state");
                }
                Bitmap bitmap = drawable instanceof BitmapDrawable
                        ? ((BitmapDrawable) drawable).getBitmap()
                        : render(drawable);
                if (bitmap == null) throw new IllegalStateException("unsupported icon");
                File png = File.createTempFile("fka-icon-", ".png", new File("/data/local/tmp"));
                try {
                    writePng(bitmap, png);
                    out.println(pkg + "\t" + Base64.encodeToString(
                            java.nio.file.Files.readAllBytes(png.toPath()), Base64.NO_WRAP));
                    out.flush();
                } finally {
                    if (!png.delete()) png.deleteOnExit();
                }
            } catch (Throwable error) {
                out.println(pkg + "\t");
                out.flush();
                error.printStackTrace(System.err);
            }
        }
    }

    private static void selfTest(PrintStream out, IPackageManager pm) throws Exception {
        List<ApplicationInfo> apps = pm.getInstalledApplications(0, null, 0);
        if (apps == null) throw new IllegalStateException("missing package list");
        if (apps.isEmpty()) throw new IllegalStateException("empty package list");
        for (ApplicationInfo info : apps) {
            if (info.packageName == null || info.packageName.isEmpty()) {
                throw new IllegalStateException("missing package name");
            }
        }
        out.println("OK " + apps.size());
    }

    private static Bitmap render(Drawable drawable) {
        int width = drawable.getIntrinsicWidth();
        int height = drawable.getIntrinsicHeight();
        if (width <= 0 || height <= 0) return null;
        width = Math.min(width, 512);
        height = Math.min(height, 512);
        Bitmap bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(bitmap);
        drawable.setBounds(0, 0, width, height);
        drawable.draw(canvas);
        return bitmap;
    }

    private static void writePng(Bitmap bitmap, File file) throws Exception {
        Class<?> type = Class.forName("android.graphics.ImageEncoder");
        Method method = type.getMethod("encodeToPng", Bitmap.class, File.class, int.class);
        Boolean success = (Boolean) method.invoke(null, bitmap, file, 100);
        if (!Boolean.TRUE.equals(success)) throw new IllegalStateException("PNG encoding failed");
    }

    private static void closeQuietly(AutoCloseable closeable) {
        try {
            closeable.close();
        } catch (Exception ignored) {
        }
    }
}
