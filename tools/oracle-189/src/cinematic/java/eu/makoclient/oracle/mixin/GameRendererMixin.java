package eu.makoclient.oracle.mixin;

import eu.makoclient.oracle.CinematicProbe;
import net.minecraft.client.MouseInput;
import net.minecraft.client.render.GameRenderer;
import org.lwjgl.opengl.Display;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Redirect;

@Mixin(GameRenderer.class)
public abstract class GameRendererMixin {
	@Redirect(method = "render(FJ)V", at = @At(value = "INVOKE", target = "Lorg/lwjgl/opengl/Display;isActive()Z"))
	private boolean makoTraceWindowActive() {
		return CinematicProbe.sampling || Display.isActive();
	}

	@Redirect(method = "render(FJ)V", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/MouseInput;updateMouse()V"))
	private void makoTraceMouse(MouseInput mouse) {
		if (CinematicProbe.sampling) {
			mouse.x = CinematicProbe.mouseX;
			mouse.y = CinematicProbe.mouseY;
		} else {
			mouse.updateMouse();
		}
	}
}
