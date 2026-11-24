package eu.makoclient.oracle.mixin;

import eu.makoclient.oracle.HandProbe;
import net.minecraft.client.render.GameRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(GameRenderer.class)
public abstract class GameRendererMatrixMixin {
	@Inject(method = "setupCamera", at = @At("TAIL"))
	private void makoRecordWorldCamera(float tickDelta, int anaglyphFilter, CallbackInfo ci) {
		HandProbe.recordGl("world_camera");
	}
}
